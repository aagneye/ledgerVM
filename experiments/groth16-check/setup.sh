#!/usr/bin/env bash
# Installs what run.sh needs on Ubuntu 24.04 (x86_64). Run as root.
set -euo pipefail

export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get install -qy --no-install-recommends \
  build-essential pkg-config libssl-dev curl ca-certificates git docker.io iptables

# Set before installing: the RISC Zero installer looks for rustc on PATH.
export PATH="$HOME/.cargo/bin:$HOME/.risc0/bin:$PATH"

command -v cargo >/dev/null ||
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
command -v rzup >/dev/null ||
  curl -sSf -L https://risczero.com/install | bash

rzup install rust
rzup install cargo-risczero 3.2.0
rzup install r0vm 3.2.0

r0vm --version
cargo --version
