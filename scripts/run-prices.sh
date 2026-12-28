#!/usr/bin/env bash
# Runs the price guest on the real ledgers in test-data/ and prints the trades, the
# journal, its digest and what the run cost. No proof is made. Needs the tools from
# setup-linux.sh and a running Docker. `run-prices.sh <testnet|pubnet>` runs only one.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$HOME/.risc0/bin:$PATH"

# With these, RISC Zero reports how many cycles went where.
export RISC0_INFO=1 RUST_LOG=${RUST_LOG:-risc0_zkvm=info}

cargo build --locked -p ledger-vm-host --example prices
prices() { "${CARGO_TARGET_DIR:-target}/debug/examples/prices" "$@"; }

for network in ${1:-testnet pubnet}; do
  echo "== $network"
  case $network in
    testnet)
      prices testnet test-data/testnet 6473657 6473660 \
        native USDC:GCZC3VUBR5SJSBTC5LNOBCL6YXEHORPVN3NWYT4MSBTJJ25VYM2X66YU
      ;;
    pubnet)
      prices pubnet test-data/pubnet 66220070 66220073 \
        native USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN
      ;;
    *) echo "unknown network: $network" && exit 1 ;;
  esac
done
