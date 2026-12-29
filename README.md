# LedgerVM

Verifiable computation over Stellar ledger data. Rust runs off-chain inside a RISC Zero zkVM, a Groth16 proof shows it ran correctly, and a Soroban contract checks that proof.

A proof shows that an approved program ran over the inputs it was given. It does not show that the inputs are real Stellar data, so LedgerVM checks that inside the program: against the validators' signatures, not by trusting a server. [docs/trust-model.md](docs/trust-model.md) says how, and whom you still have to trust. From ledgers checked that way it works out average prices of Stellar's own exchange: [docs/prices.md](docs/prices.md) has the rules.

## Status (29 December 2026)

Milestone 7 of 12, as [the status file](reports/milestone-status.md) records. The parts work, and Milestone 8 joins them:

- A contract on Stellar's test network accepts a real Groth16 proof of a tiny guest, and refuses fakes. That guest only hashes its input.
- A second guest checks real ledgers of testnet and mainnet.
- A third guest makes the same checks, then takes the trades of two assets out of those ledgers and works out their average price over time (TWAP) and by volume (VWAP). There is [a real proof](proofs/milestone-6) of it, about four ledgers of testnet.
- A second contract accepts that proof and keeps the price, in tests. It is on no public network yet.

Exchanges that run as contracts (Soroban AMMs) are not included.

| # | Goal | State |
|---|---|---|
| 0 | Audit and feasibility | partly: [findings](docs/upstream-findings.md), [laptop proof test](docs/laptop-proof.md). The Mac's source audit is not pushed yet |
| 1 | Pinned toolchains and a tiny guest with a fixed image ID | [done](docs/milestone-1.md); two machines give the same ID |
| 2 | One real Groth16 proof, checked on a second machine | [done](docs/milestone-2.md); not checked on a Mac yet |
| 3 | Fixed verifier and a small consumer contract on testnet | [done](docs/milestone-3.md); not audited |
| 4 | Stellar ledger data checked inside the guest | [done](docs/milestone-4.md), as a run without a proof |
| 5 | Trades taken from that data, with TWAP and VWAP | [done](reports/milestone-5.md), as a run without a proof |
| 6 | A real proof of the price guest, checked by a separate program | [the proof is done](reports/milestone-6.md); a run on a GPU server is not |
| 7 | A second consumer contract that reads the prices and checks them | [done](reports/milestone-7.md), not deployed |
| 8 | One full run, from real ledgers to a contract | |
| 9 | Security review, fuzzing and attack tests | |
| 10 | Speed, limits and recovery, measured | |
| 11 | Everything built and tested from scratch, then no more changes | |
| 12 | Licence, documents and submission | |

## See it on Stellar

| On testnet | |
|---|---|
| The contract that checks proofs | [`CAVDVLHDAO7R2XP3THQMZ6TXKYU7WT7PWQKDKB4R36MISEYLA2WY75IM`](https://stellar.expert/explorer/testnet/contract/CAVDVLHDAO7R2XP3THQMZ6TXKYU7WT7PWQKDKB4R36MISEYLA2WY75IM) |
| The contract that records proved results | [`CCMTRIA73AX2V7GOZSKCAJF62FQZOBOFMSXDSV6E5UF23IDKBDKCXM5I`](https://stellar.expert/explorer/testnet/contract/CCMTRIA73AX2V7GOZSKCAJF62FQZOBOFMSXDSV6E5UF23IDKBDKCXM5I) |
| The real proof, accepted | [`dd2e4137…`](https://stellar.expert/explorer/testnet/tx/dd2e4137c4f549d2861967bc29468f52cd29cdc1800ac8009d6767011e33dbc4) |
| The same proof with one bit changed, refused | [`4c4de09a…`](https://stellar.expert/explorer/testnet/tx/4c4de09a7a344d81c9d28e9e73c499cde89cc99765c43fee491b46ead3aee852) |
| The same proof claiming another result, refused | [`72d9ec81…`](https://stellar.expert/explorer/testnet/tx/72d9ec815a5dc918e6650709df03108f5bce676061a940b3a964ead85bfc9ab7) |

To see it happen with your own copy of the contracts, install [Rust](https://rustup.rs) and the [Stellar CLI](https://developers.stellar.org/docs/tools/cli), then run this. It takes a few minutes and uses only free test money:

```bash
./scripts/testnet-demo.sh
```

## Check the proof yourself

This needs only [rustup](https://rustup.rs): no Docker, no keys, no account.

```bash
cargo run --release -p ledgervm -- verify proofs/milestone-6/testnet-6473657-6473660/proof.json
```

It prints `VALID`, and the price that was proved: XLM on testnet, from four ledgers that Stellar's validators signed. Change any digit of the seal or the journal and it prints `REFUSED` with the reason. [docs/proving.md](docs/proving.md) explains the proof file, how to make one, and why this must not protect real money yet.

## Run the checks

On Ubuntu 24.04, x86_64 (WSL2 works), with about 20 GB of free disk:

```bash
./scripts/setup-linux.sh   # once; asks for sudo to install packages
./scripts/check.sh
```

The first run downloads RISC Zero's guest builder image (1.7 GB). See [docs/guest-build.md](docs/guest-build.md).

To see the price guest work on real ledgers, with its trades, journal and cost:

```bash
./scripts/run-prices.sh
```

A second program works out the same prices without any of this code, and compares the trades with Stellar's public server. It needs only [Node.js](https://nodejs.org):

```bash
node scripts/check-prices.mjs
```

## Layout

| Folder | What it holds |
|---|---|
| `crates/ledger-vm-core` | The tiny guest's input format, and the journal of the Stellar guest |
| `crates/stellar-auth` | Every check on Stellar's ledgers. Runs in the Stellar guest and the price guest, and anywhere else |
| `crates/sdex-prices` | Takes trades out of checked ledgers and works out the prices. Runs in the price guest, and anywhere else |
| `crates/price-journal` | The journal of the price guest. Needs nothing else, so a contract can use it |
| `crates/stellar-archive` | Reads the files of Stellar's history archives and makes the Stellar guest's input. Not trusted |
| `crates/proof-artifact` | The proof file's format, and every check it must pass |
| `cli` | `ledgervm verify`: checks a proof file, and cannot make one |
| `proofs` | Real proofs. Those of the tiny guest have the payload they were made from next to them |
| `methods` | Builds the three guests in the pinned container |
| `methods/guest` | The tiny guest, with its own workspace and lockfile. `methods/IMAGE_ID` records its ID |
| `methods/stellar-guest` | The guest that checks ledgers. Its `IMAGE_ID` is next to it |
| `methods/price-guest` | The guest that works out prices. Its `IMAGE_ID` is next to it |
| `host` | Runs the guests, proves the tiny one and the price guest, and tests them |
| `quorum-sets` | The validators that testnet and mainnet rely on |
| `test-data` | Eight real ledgers, and where they come from |
| `contracts/consumer_twap` | The Soroban contract that records a result only with a valid proof |
| `contracts/groth16-verifier` | Nethermind's proof checker for Soroban, with RISC Zero 3.2.0's settings |
| `reports` | What was built and checked in the later milestones |
| `experiments/groth16-check` | The one-off Groth16 test of the Windows laptop |
