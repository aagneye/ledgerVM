# LedgerVM

Verifiable computation over Stellar ledger data. Rust runs off-chain inside a RISC Zero zkVM, a Groth16 proof shows it ran correctly, and a Soroban contract checks that proof.

A proof shows that an approved program ran over the inputs it was given. It does not show that the inputs are real Stellar data. LedgerVM has to check that separately, inside the program.

## Status (27 December 2026)

Milestone 0: audit and feasibility. There is no application code yet.

| Part of Milestone 0 | Machine | State |
|---|---|---|
| Source audit (RISC Zero, Stellar verifier, SDK, Stellar data) | Mac | being done |
| Can this laptop make a real Groth16 proof? | Windows, WSL2 | [yes](docs/laptop-proof.md) |

**Read first:** [docs/upstream-findings.md](docs/upstream-findings.md). Nethermind's Stellar verifier cannot be used as it is.

## Milestones

| # | Goal |
|---|---|
| 0 | Audit and feasibility |
| 1 | Pinned toolchains and a tiny guest with a fixed image ID |
| 2 | One real Groth16 proof, checked on a second machine |
| 3 | Fixed verifier and a small consumer contract on testnet |
| 4 | Stellar ledger data checked inside the guest |
| 5 | Trades taken from that data, with TWAP and VWAP |
| 6 | One full run, from real ledgers to a contract |
| 7 | Attack tests, command-line verifier, documents |
| 8 | Read-only web page |
