#!/usr/bin/env bash
# Shows the contracts at work on Stellar's test network. It creates a new copy of both,
# sends four fakes, the real proof, and the same result a second time. Each is a real
# transaction that anyone can look up. It stops if any answer is not the expected one.
#
# Needs Rust and the Stellar CLI (tested with 30.1.0), and takes a few minutes, mostly for
# the first build. The first run creates a throwaway key named ledgervm-demo, and each run
# asks for free test money. The Stellar CLI keeps the key outside this repository.
#
#   ./scripts/testnet-demo.sh
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
export STELLAR_NETWORK=testnet STELLAR_ACCOUNT=ledgervm-demo
# The CLI would also take these from older variables (SOROBAN_RPC_URL) or a .env file, and send
# everything to another network than the one named above.
export STELLAR_RPC_URL=https://soroban-testnet.stellar.org
export STELLAR_NETWORK_PASSPHRASE='Test SDF Network ; September 2015'
explorer=https://stellar.expert/explorer/testnet

# --quiet also hides the reason when a command fails.
stellar() { command stellar --quiet "$@"; }
trap '[ $? = 0 ] || echo "Stopped by an error. To see it, remove --quiet from this script." >&2' EXIT
field() { sed -n "s/^ *\"$1\": \"\(.*\)\",\$/\1/p" "proofs/milestone-2/$2.json"; }
seal=$(field seal proof)
journal=$(field journal proof)
image_id=$(cat methods/IMAGE_ID)

stellar keys public-key "$STELLAR_ACCOUNT" >/dev/null 2>&1 ||
  stellar keys generate "$STELLAR_ACCOUNT"
# Every time, because testnet's accounts disappear when Stellar resets it.
stellar keys fund "$STELLAR_ACCOUNT"

cargo build --release --locked --target wasm32v1-none --manifest-path contracts/Cargo.toml
wasm=${CARGO_TARGET_DIR:-contracts/target}/wasm32v1-none/release
verifier=$(stellar contract deploy --wasm "$wasm/groth16_verifier.wasm")
consumer=$(stellar contract deploy --wasm "$wasm/consumer_twap.wasm" -- \
  --verifier "$verifier" --image_id "$image_id")
echo
echo "Verifier: $explorer/contract/$verifier"
echo "Consumer: $explorer/contract/$consumer"
echo

# The consumer's name for its record of a journal. A transaction must list what it touches.
record() { perl -MDigest::SHA=sha256_hex -e 'print sha256_hex(pack "H*", shift)' "$image_id$1"; }

# The Stellar CLI does not send a transaction that fails its trial run, and the fakes must
# fail. So this prepares the real submission once, and changes it before signing.
real=$(stellar contract invoke --id "$consumer" --build-only -- \
  submit --seal "$seal" --journal "$journal" | stellar tx simulate | stellar tx decode)
errors=([1]=WrongSelector [2]=InvalidProof [3]=AlreadyAccepted)

# attempt <expected answer> <what is sent> <seal> <journal>
attempt() {
  local tx hash answer code
  tx=$(sed "s/$seal/$3/; s/$journal/$4/; s/$(record "$journal")/$(record "$4")/" <<<"$real" |
    stellar tx encode | stellar tx update sequence-number next |
    stellar tx sign --sign-with-key "$STELLAR_ACCOUNT")
  hash=$(stellar tx hash "$tx")
  if stellar tx send "$tx" >/dev/null; then
    answer=accepted
  else
    code=$(stellar tx fetch events --hash "$hash" |
      sed -n 's/.*"host_fn_failed"},{"error":{"contract":\([0-9]*\)}.*/\1/p')
    answer=${errors[${code:-0}]:-failed}
  fi
  printf '%-15s  %-38s  %s\n' "$answer" "$2" "$explorer/tx/$hash"
  [ "$answer" = "$1" ] || { echo "expected: $1"; exit 1; }
}

# In hex a seal is the selector (8 digits), then the points A (128), B (256) and C (128).
last_bit_changed=${seal%?}$(printf %x $((0x${seal: -1} ^ 1)))
points_swapped=${seal:0:8}${seal:392}${seal:136:256}${seal:8:128}
other_journal=${journal%?}$(printf %x $((0x${journal: -1} ^ 1)))

attempt InvalidProof "the proof with one bit changed" "$last_bit_changed" "$journal"
attempt InvalidProof "the proof with two points swapped" "$points_swapped" "$journal"
attempt InvalidProof "the proof with another result" "$seal" "$other_journal"
attempt WrongSelector "the proof labelled for RISC Zero 3.1.0" "e71e6620${seal:8}" "$journal"
attempt accepted "the real proof" "$seal" "$journal"
attempt AlreadyAccepted "the same result with a second proof" "$(field seal second-proof)" "$journal"

since=$(stellar contract invoke --id "$consumer" --send no -- \
  accepted_at --journal "$journal")
[[ $since =~ ^[0-9]+$ ]] || { echo "expected a ledger number, got: $since"; exit 1; }
echo
echo "On record since ledger $since."
