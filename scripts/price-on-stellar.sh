#!/usr/bin/env bash
# Creates a price contract on a Stellar network, offers it changed copies of a proof, which it
# has to refuse, then the real proof, and reads the price back. It stops if any answer is not
# the expected one. Needs Rust and the Stellar CLI (tested with 30.1.0).
#
#   ./scripts/price-on-stellar.sh <local|testnet> <testnet|pubnet> <base> <quote> <proof.json>
#
# The first word is where the contract goes: "testnet", or "local" for a network of your own,
# which `stellar container start local` starts in Docker. The next three are the market the
# contract is for: the network whose ledgers were proved, and the two assets, written as
# "native" or CODE:ISSUER.
#
# Both networks use free test money only. The script creates a throwaway key named
# ledgervm-demo, or uses the one in STELLAR_ACCOUNT. The Stellar CLI keeps it outside this
# repository.
#
# The new contract's limits. NOT for real use: they are so loose that the proofs in proofs/
# still pass in years. docs/price-consumer.md suggests others.
max_age_ms=${LEDGERVM_MAX_AGE_MS:-315360000000}       # how old the start may be: 10 years
min_duration_ms=${LEDGERVM_MIN_DURATION_MS:-10000}    # how long the average must be: 10 s
min_base_volume=${LEDGERVM_MIN_BASE_VOLUME:-1}        # how much was traded, in 0.0000001
max_deviation_bps=${LEDGERVM_MAX_DEVIATION_BPS:-100}  # TWAP against VWAP, in 0.01%
set -euo pipefail
[ $# -eq 5 ] || { sed -n '2,18s/^# \{0,1\}//p' "$0"; exit 2; }
# Both are set here and not left to the CLI: it would also take them from older variables
# (SOROBAN_RPC_URL) or a .env file, and send everything to a network nobody named.
case $1 in
  local)
    export STELLAR_RPC_URL=http://localhost:8000/rpc
    export STELLAR_NETWORK_PASSPHRASE='Standalone Network ; February 2017'
    explorer=local:/
    ;;
  testnet)
    export STELLAR_RPC_URL=https://soroban-testnet.stellar.org
    export STELLAR_NETWORK_PASSPHRASE='Test SDF Network ; September 2015'
    explorer=https://stellar.expert/explorer/testnet
    ;;
  *) echo "only for test networks, not: $1" && exit 1 ;;
esac
network=$2 base=$3 quote=$4 proof=$(cd "$(dirname "$5")" && pwd)/$(basename "$5")
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
export STELLAR_NETWORK=$1 STELLAR_ACCOUNT=${STELLAR_ACCOUNT:-ledgervm-demo}
field() { sed -n "s/^ *\"$1\": \"\(.*\)\",\{0,1\}\$/\1/p" "$2"; }

echo "== The proof, checked on this machine (the first build takes a minute or two)"
ledgervm() { cargo run --release --locked -q -p ledgervm -- "$@"; }
ledgervm verify "$proof"
seal=$(field seal "$proof") journal=$(field journal "$proof")
# 260 and 292 bytes, in hex.
[ ${#seal} -eq 520 ] && [ ${#journal} -eq 584 ] || { echo "not a Groth16 proof of prices: $5" && exit 1; }

echo "== A contract for $base in $quote, from ledgers of $network"
settings=$(ledgervm settings "$network" "$base" "$quote")
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT
echo "Building the two contracts. The first time takes a few minutes ..."
# Unlike `cargo build`, this leaves the path of Cargo's folder out of the files.
for package in groth16-verifier price-consumer; do
  stellar contract build --manifest-path contracts/Cargo.toml --package $package --locked --out-dir "$build" >/dev/null 2>"$build/log" ||
    { cat "$build/log" && exit 1; }
done

# Shows what the CLI reports only if it fails.
quietly() { stellar "$@" 2>"$build/log" || { cat "$build/log" >&2 && return 1; }; }
stellar keys public-key "$STELLAR_ACCOUNT" >/dev/null 2>&1 || quietly keys generate "$STELLAR_ACCOUNT"
# Every time, because these networks are reset now and then.
quietly keys fund "$STELLAR_ACCOUNT"
verifier=$(quietly contract deploy --wasm "$build/groth16_verifier.wasm")
price_contract() { # <how much must have been traded>
  quietly contract deploy --wasm "$build/price_consumer.wasm" -- --config "${settings%\}}
    , \"verifier\": \"$verifier\"
    , \"max_age_ms\": $max_age_ms
    , \"min_duration_ms\": $min_duration_ms
    , \"min_base_volume\": \"$1\"
    , \"max_deviation_bps\": $max_deviation_bps
  }"
}
consumer=$(price_contract "$min_base_volume")
echo "Verifier: $explorer/contract/$verifier"
echo "Prices:   $explorer/contract/$consumer"
echo "Limits:   $max_age_ms ms old, $min_duration_ms ms long, $min_base_volume traded, $max_deviation_bps bps apart"

echo "== What it answers"
call() { stellar contract invoke --id "$consumer" "$@"; }
# refused <error number> <its name> <what is sent> <seal> <journal>
# The network runs the contract on these without recording a transaction: a trial run.
refused() {
  local answer
  if answer=$(call --send no -- submit --seal "$4" --journal "$5" 2>&1); then
    echo "expected $2, but it was accepted: $3" && exit 1
  fi
  grep -q "Error(Contract, #$1)" <<<"$answer" || { echo "expected $2 for: $3" && echo "$answer" && exit 1; }
  printf '%-16s %s\n' "$2" "$3"
}
# In hex a seal is the selector (8 digits), then the proof. A journal ends in the TWAP and the
# VWAP (32 digits each), and the number of decimals (8).
flip() { printf '%s%x%s' "${1:0:$2}" $((0x${1:$2:1} ^ 1)) "${1:$(($2 + 1))}"; }
refused 1 WrongSelector "the proof labelled for RISC Zero 3.1.0" "e71e6620${seal:8}" "$journal"
refused 2 InvalidProof "the proof with one bit changed" "$(flip "$seal" $((${#seal} - 1)))" "$journal"
refused 2 InvalidProof "the proof with another price, 0.00000000000001 off" "$seal" "$(flip "$journal" 543)"
refused 7 WrongNetwork "the proof with another network" "$seal" "$(flip "$journal" 8)"
refused 4 WrongLength "the proof with half a journal" "$seal" "${journal:0:292}"

quietly contract invoke --id "$consumer" --send yes -- submit --seal "$seal" --journal "$journal" >/dev/null
printf '%-16s %s\n' accepted "the real proof, in a transaction"
refused 3 AlreadyAccepted "the real proof a second time" "$seal" "$journal"

echo "== The same proof, for a contract that wants a busier market"
# The volume is in the 32 digits before the quote's volume, the TWAP, the VWAP and the decimals.
# Any real one fits in the last 16 of them.
traded=$((16#${journal:464:16}))
stricter=$(price_contract $((traded * 10)))
consumer=$stricter refused 17 VolumeTooSmall "a valid proof, but this one asks for ten times the trading" "$seal" "$journal"

echo "== The price, read from the contract"
price=$(quietly contract invoke --id "$consumer" --send no -- fresh_price)
echo "$price"
grep -q "\"$(field journal_digest "$proof")\"" <<<"$price" || { echo "this is not the price that was proved" && exit 1; }
# The contract keeps whole numbers. The last 14 digits are the decimals.
decimals() {
  local n
  n=$(sed -n "s/.*\"$1\":\"\([0-9]*\)\".*/\1/p" <<<"$price")
  while [ ${#n} -lt 15 ]; do n=0$n; done
  echo "${n:0:$((${#n} - 14))}.${n:$((${#n} - 14))}"
}
echo "1 ${base/#native/XLM} = $(decimals twap) $quote by time, $(decimals vwap) by volume"
