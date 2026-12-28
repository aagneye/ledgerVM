#!/usr/bin/env bash
# On the CPU, RISC Zero makes the Groth16 proof in a Docker image that it looks up by its tag.
# This fetches the exact image we know and gives it that tag.
set -euo pipefail
image=risczero/risc0-groth16-prover
digest=sha256:400f9671d1d89daeb1f6e9c4f5694cb7ac4b89e8d0e13945375dca0083815ac7
docker pull -q "$image@$digest"
docker tag "$image@$digest" "$image:v2026-12-01.1"
