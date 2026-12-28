#!/usr/bin/env bash
# Makes one real Groth16 proof, writes the proof file, and checks it with the
# separate verifier. x86_64 Linux only. Needs the tools from setup-linux.sh.
#
#   ./scripts/prove.sh <payload file> <proof.json>          on the CPU
#   ./scripts/prove.sh --gpu <payload file> <proof.json>    on an NVIDIA GPU
set -euo pipefail

features=()
if [ "${1:-}" = --gpu ]; then
  features=(--features cuda)
  shift
fi
[ $# -eq 2 ] || { echo "usage: $0 [--gpu] <payload file> <proof.json>"; exit 2; }
[ -f "$1" ] || { echo "no such file: $1"; exit 1; }
[ -d "$(dirname "$2")" ] || { echo "no such folder: $(dirname "$2")"; exit 1; }
payload=$(realpath "$1") out=$(realpath "$2")

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$HOME/.risc0/bin:/usr/local/cuda/bin:$PATH"

[ "$(uname -sm)" = "Linux x86_64" ] || { echo "proofs can only be made on x86_64 Linux"; exit 1; }
docker info >/dev/null 2>&1 || { echo "Docker is not running, or this user may not use it"; exit 1; }

if [ ${#features[@]} -eq 0 ]; then
  # On the CPU the last step runs in this image, which RISC Zero looks up by its
  # tag. Fetch the exact image we know and give it that tag.
  image=risczero/risc0-groth16-prover
  digest=sha256:400f9671d1d89daeb1f6e9c4f5694cb7ac4b89e8d0e13945375dca0083815ac7
  docker pull -q "$image@$digest"
  docker tag "$image@$digest" "$image:v2026-12-01.1"
fi

cargo run --release --locked -p ledger-vm-host "${features[@]}" -- prove "$payload" "$out"
# This program cannot make proofs and trusts nothing the prover wrote.
cargo run --release --locked -p ledgervm -- verify "$out"
