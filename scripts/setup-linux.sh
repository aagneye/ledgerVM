#!/usr/bin/env bash
# Installs the pinned tools on Ubuntu 24.04 (x86_64). Run as root.
# With --gpu it also installs what proving on an NVIDIA GPU needs, except the
# driver and the CUDA toolkit.
set -euo pipefail
cd "$(dirname "$0")/.."
gpu=no
if [ "${1:-}" = --gpu ]; then gpu=yes; fi

export DEBIAN_FRONTEND=noninteractive
apt-get update -q
packages=(build-essential pkg-config libssl-dev curl ca-certificates git)
# docker-buildx: the guest build writes its output with BuildKit.
command -v docker >/dev/null || packages+=(docker.io docker-buildx)
if [ $gpu = yes ]; then packages+=(protobuf-compiler libclang-dev); fi
apt-get install -qy --no-install-recommends "${packages[@]}"

# Set before installing: the RISC Zero installer looks for rustc on PATH.
export PATH="$HOME/.cargo/bin:$HOME/.risc0/bin:$PATH"
# The default is the version rust-toolchain.toml names, so only one copy is installed.
channel=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
command -v rustup >/dev/null ||
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain "$channel"
command -v rzup >/dev/null ||
  curl -sSf -L https://risczero.com/install | bash

rustup toolchain install # adds the components and target in rust-toolchain.toml
rzup install rust 1.97.0
rzup install cargo-risczero 3.2.0
rzup install r0vm 3.2.0
if [ $gpu = yes ]; then
  rzup install risc0-groth16 0.3.0
  PATH="/usr/local/cuda/bin:$PATH" command -v nvcc >/dev/null ||
    echo "nvcc is missing: install NVIDIA's CUDA toolkit (12.8 is the version tested)"
fi
