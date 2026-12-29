#!/usr/bin/env bash
# The demo, in one command: a contract on Stellar's test network that takes a real proof of a
# real price, and refuses everything else. It needs Rust and the Stellar CLI (tested with
# 30.1.0), and uses free test money only.
#
#   ./scripts/demo.sh          on testnet
#   ./scripts/demo.sh local    on a network of your own: stellar container start local
#
# The proof is of XLM's price in Circle's test USDC, from twelve testnet ledgers with ten trades.
# docs/end-to-end.md shows how to make one from the newest ledgers.
set -euo pipefail
cd "$(dirname "$0")/.."
exec ./scripts/price-on-stellar.sh "${1:-testnet}" testnet native \
  USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5 \
  proofs/milestone-8/testnet-6497651-6497662/proof.json
