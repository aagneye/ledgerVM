#!/usr/bin/env bash
# Installs the pinned tools on Ubuntu 24.04 (x86_64). Run as root.
set -euo pipefail
cd "$(dirname "$0")/.."

export DEBIAN_FRONTEND=noninteractive
apt-get update -q
# docker-buildx: the guest build writes its output with BuildKit.
apt-get install -qy --no-install-recommends \
  build-essential pkg-config libssl-dev curl ca-certificates git docker.io docker-buildx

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
