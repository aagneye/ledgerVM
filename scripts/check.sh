#!/usr/bin/env bash
# Runs every check. Needs the tools from setup-linux.sh and a running Docker.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$HOME/.risc0/bin:$PATH"

docker info >/dev/null 2>&1 || { echo "Docker is not running, or this user may not use it"; exit 1; }

echo "== guests: their source"
for guest in methods/guest methods/stellar-guest methods/price-guest; do
  cargo fmt --manifest-path $guest/Cargo.toml --check
  cargo clippy --manifest-path $guest/Cargo.toml --locked -- -D warnings
done

echo "== host, shared crates and guests (the guests are built in Docker)"
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked

echo "== Soroban contracts"
cd contracts
cargo fmt --all --check
# Not on groth16-verifier: that code is Nethermind's, and stays as they wrote it.
cargo clippy -p consumer-twap --all-targets --no-deps --locked -- -D warnings
cargo test --locked
cargo build --release --locked --target wasm32v1-none

echo "All checks passed."
