# LedgerVM

Verifiable computation over Stellar ledger data. Rust runs off-chain inside a RISC Zero zkVM, a Groth16 proof shows it ran correctly, and a Soroban contract checks that proof.

A proof shows that an approved program ran over the inputs it was given. It does not show that the inputs are real Stellar data. LedgerVM has to check that separately, inside the program.

## Status (27 December 2026)

Milestone 1 of 8: the workspaces, pinned tools and a tiny guest with a fixed image ID. The guest only hashes its input. Nothing reads Stellar data yet, and no contract checks a proof yet.

| # | Goal | State |
|---|---|---|
| 0 | Audit and feasibility | partly: [findings](docs/upstream-findings.md), [laptop proof test](docs/laptop-proof.md). The Mac's source audit is not pushed yet |
| 1 | Pinned toolchains and a tiny guest with a fixed image ID | [done on one machine](docs/milestone-1.md) |
| 2 | One real Groth16 proof, checked on a second machine | |
| 3 | Fixed verifier and a small consumer contract on testnet | |
| 4 | Stellar ledger data checked inside the guest | |
| 5 | Trades taken from that data, with TWAP and VWAP | |
| 6 | One full run, from real ledgers to a contract | |
| 7 | Attack tests, command-line verifier, documents | |
| 8 | Read-only web page | |

**Read before Milestone 3:** Nethermind's Stellar verifier cannot be used as it is. See [docs/upstream-findings.md](docs/upstream-findings.md).

## Run the checks

On Ubuntu 24.04, x86_64 (WSL2 works), with about 20 GB of free disk:

```bash
./scripts/setup-linux.sh   # once, as root
./scripts/check.sh
```

The first run downloads RISC Zero's guest builder image (1.7 GB). See [docs/guest-build.md](docs/guest-build.md).

## Layout

| Folder | What it holds |
|---|---|
| `crates/ledger-vm-core` | The input format the guest and host share |
| `methods` | Builds the guest in the pinned container; `IMAGE_ID` records its ID |
| `methods/guest` | The guest, with its own workspace and lockfile |
| `host` | Runs the guest without proving, and its tests |
| `contracts` | Soroban contracts, a separate workspace |
| `experiments/groth16-check` | The one-off Groth16 test of the Windows laptop |
