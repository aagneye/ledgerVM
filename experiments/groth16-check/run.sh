#!/usr/bin/env bash
# Makes one real Groth16 proof and records time and memory. Linux x86_64 only.
set -euo pipefail
cd "$(dirname "$0")"

export PATH="$HOME/.cargo/bin:$HOME/.risc0/bin:$PATH"
export RISC0_DEV_MODE=0
export RISC0_INFO=1
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/target-groth16-check}"
out="${1:-artifacts}"

image=risczero/risc0-groth16-prover:v2026-12-01.1
digest=sha256:400f9671d1d89daeb1f6e9c4f5694cb7ac4b89e8d0e13945375dca0083815ac7

if ! docker info >/dev/null 2>&1; then
  dockerd >/var/log/dockerd.log 2>&1 &
  for _ in $(seq 40); do docker info >/dev/null 2>&1 && break; sleep 1; done
  docker info >/dev/null 2>&1 || { tail -20 /var/log/dockerd.log; exit 1; }
fi
docker image inspect "$image" >/dev/null 2>&1 || docker pull -q "$image"
docker image inspect --format '{{join .RepoDigests " "}}' "$image" | grep -q "$digest" ||
  { echo "FAIL: the prover image is not the expected one"; exit 1; }

cargo build --release

# Sample memory once a second: the whole machine, so the prover container counts.
total=$(awk '/MemTotal/ {print $2}' /proc/meminfo)
before=$(awk '/MemAvailable/ {print $2}' /proc/meminfo)
low=$(mktemp) vram=$(mktemp)
echo "$before" >"$low"
echo 0 >"$vram"
(
  while sleep 1; do
    now=$(awk '/MemAvailable/ {print $2}' /proc/meminfo)
    if [ "$now" -lt "$(cat "$low")" ]; then echo "$now" >"$low"; fi
    if command -v nvidia-smi >/dev/null; then
      used=$(nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits 2>/dev/null | head -1 || true)
      if [ -n "$used" ] && [ "$used" -gt "$(cat "$vram")" ]; then echo "$used" >"$vram"; fi
    fi
  done
) &
sampler=$!
trap 'kill $sampler 2>/dev/null || true' EXIT

"$CARGO_TARGET_DIR/release/host" prove "$out"

echo "memory: machine $((total / 1024)) MiB, in use before proving $(((total - before) / 1024)) MiB, peak $(((total - $(cat "$low")) / 1024)) MiB"
echo "peak GPU memory: $(cat "$vram") MiB"
