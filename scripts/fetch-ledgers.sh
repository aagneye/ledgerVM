#!/usr/bin/env bash
# Downloads ledgers from the history archives that Stellar's foundation publishes, and cuts
# out what the guest needs. Nothing it downloads has to be trusted: the guest checks all of
# it. Needs curl, gunzip and Rust.
#
#   ./scripts/fetch-ledgers.sh <testnet|pubnet> <first ledger> <last ledger> <folder>
#   ./scripts/fetch-ledgers.sh <testnet|pubnet> latest <how many> <folder>
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
[ $# -eq 4 ] || { sed -n '2,7s/^# \{0,1\}//p' "$0"; exit 2; }
network=$1 folder=$4
case $network in
  testnet) archive=https://history.stellar.org/prd/core-testnet/core_testnet_001 ;;
  pubnet) archive=https://history.stellar.org/prd/core-live/core_live_001 ;;
  *) echo "unknown network: $network" && exit 1 ;;
esac
get() { curl -sS --fail --retry 3 "$archive/$1"; }

if [ "$2" = latest ]; then
  newest=$(get .well-known/stellar-history.json | sed -n 's/.*"currentLedger": *\([0-9]*\).*/\1/p')
  # What validators signed about a ledger vouches for the one before it, so the newest
  # ledger can only be a witness.
  last=$((newest - 1)) first=$((newest - $3))
else
  first=$2 last=$3
fi
[ "$first" -gt 0 ] && [ "$first" -le "$last" ] || { echo "no such range: $first to $last"; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$folder"
folder=$(cd "$folder" && pwd)
cd "$(dirname "$0")/.."

for kind in ledger results transactions scp; do
  # One file holds 64 ledgers and is named after the last of them.
  for ((checkpoint = first | 63; ; checkpoint += 64)); do
    name=$(printf %08x $checkpoint)
    get "$kind/${name:0:2}/${name:2:2}/${name:4:2}/$kind-$name.xdr.gz" | gunzip >>"$work/$kind.xdr"
    ((checkpoint < last + 1)) || break
  done
  from=$first to=$last
  case $kind in transactions | scp) from=$((last + 1)) to=$((last + 1)) ;; esac
  cargo run --locked -q -p stellar-archive --example cut -- \
    "$kind" "$from" "$to" "$work/$kind.xdr" "$folder/$kind.xdr"
done
echo "$network ledgers $first to $last are in $folder"
