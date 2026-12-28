# LedgerVM

Verifiable computation over Stellar ledger data. Rust runs off-chain inside a RISC Zero zkVM, a Groth16 proof shows it ran correctly, and a Soroban contract checks that proof.

A proof shows that an approved program ran over the inputs it was given. It does not show that the inputs are real Stellar data. LedgerVM has to check that separately, inside the program.

## Status (28 December 2026)

Milestone 2 of 8: there is one real Groth16 proof of a tiny guest, and a small program that checks it on any machine. The guest only hashes its input. Nothing reads Stellar data yet, and no contract checks a proof yet.

| # | Goal | State |
|---|---|---|
| 0 | Audit and feasibility | partly: [findings](docs/upstream-findings.md), [laptop proof test](docs/laptop-proof.md). The Mac's source audit is not pushed yet |
| 1 | Pinned toolchains and a tiny guest with a fixed image ID | [done](docs/milestone-1.md); two machines give the same ID |
| 2 | One real Groth16 proof, checked on a second machine | [done](docs/milestone-2.md); not checked on a Mac yet |
| 3 | Fixed verifier and a small consumer contract on testnet | |
| 4 | Stellar ledger data checked inside the guest | |
| 5 | Trades taken from that data, with TWAP and VWAP | |
| 6 | One full run, from real ledgers to a contract | |
| 7 | Attack tests, command-line verifier, documents | |
| 8 | Read-only web page | |

**Read before Milestone 3:** Nethermind's Stellar verifier cannot be used as it is. See [docs/upstream-findings.md](docs/upstream-findings.md).

## Check the proof yourself

This needs only [rustup](https://rustup.rs): no Docker, no keys, no account.

```bash
cargo run --release -p ledgervm -- verify proofs/milestone-2/proof.json
```

It prints `VALID`. Change any digit of the seal or the journal and it prints `REFUSED` with the reason. [docs/proving.md](docs/proving.md) explains the proof file, how to make one, and why this must not protect real money yet.

## Run the checks

On Ubuntu 24.04, x86_64 (WSL2 works), with about 20 GB of free disk:

```bash
./scripts/setup-linux.sh   # once; asks for sudo to install packages
./scripts/check.sh
```

The first run downloads RISC Zero's guest builder image (1.7 GB). See [docs/guest-build.md](docs/guest-build.md).

## Layout

| Folder | What it holds |
|---|---|
| `crates/ledger-vm-core` | The input format the guest and host share |
| `crates/proof-artifact` | The proof file's format, and every check it must pass |
| `cli` | `ledgervm verify`: checks a proof file, and cannot make one |
| `proofs` | Real proofs, each with the payload it was made from |
| `methods` | Builds the guest in the pinned container; `IMAGE_ID` records its ID |
| `methods/guest` | The guest, with its own workspace and lockfile |
| `host` | Runs the guest, proves it, and its tests |
| `contracts` | Soroban contracts, a separate workspace |
| `experiments/groth16-check` | The one-off Groth16 test of the Windows laptop |
