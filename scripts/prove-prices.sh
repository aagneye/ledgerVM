#!/usr/bin/env bash
# Makes one real proof of the price guest: first a STARK proof, saved as its own file, then a
# Groth16 proof made from it. Then checks both with the separate verifier. x86_64 Linux only.
# Needs the tools from setup-linux.sh.
#
#   ./scripts/prove-prices.sh [--gpu] <testnet|pubnet> <archive folder> <first ledger> \
#       <last ledger> <base> <quote> <output folder>
#
# If it is interrupted, run the same command again: it goes on after the last finished file.
# With too little memory for the CPU, set LEDGERVM_SEGMENT_PO2=19 or 18: slower, but smaller.
set -euo pipefail

features=()
if [ "${1:-}" = --gpu ]; then
  features=(--features cuda)
  shift
fi
[ $# -eq 7 ] || { sed -n '2,10s/^# \{0,1\}//p' "$0"; exit 2; }
network=$1 archive=$(realpath "$2") first=$3 last=$4 base=$5 quote=$6
mkdir -p "$7"
out=$(realpath "$7")

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$HOME/.risc0/bin:/usr/local/cuda/bin:$PATH"

[ "$(uname -sm)" = "Linux x86_64" ] || { echo "proofs can only be made on x86_64 Linux"; exit 1; }
docker info >/dev/null 2>&1 || { echo "Docker is not running, or this user may not use it"; exit 1; }
# On the CPU the last step runs in Docker.
[ ${#features[@]} -gt 0 ] || ./scripts/groth16-image.sh

host() { cargo run --release --locked -p ledger-vm-host "${features[@]}" -- "$@"; }

# Refuses a folder that was used for another request.
host price-input "$network" "$archive" "$first" "$last" "$base" "$quote" "$out/input.bin"
host prove-prices "$out/input.bin" "$out/stark.json" "$out/proof.json"

# This program cannot make proofs and trusts nothing the prover wrote.
for file in "$out/stark.json" "$out/proof.json"; do
  cargo run --release --locked -p ledgervm -- verify "$file"
done
