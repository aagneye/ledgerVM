# Milestone 11: everything from scratch, then no more changes

29 December 2026. Goal: build and check the whole project once more from a new clone, compare every proof and program with what was recorded, and then stop changing code.

## 1. Verdict: PASS

## 2. The freeze

**Commit `aa52e3d`.** After it, only documents and pictures may change. Section 9 has the command that checks this.

It is the second freeze. The first was `ff12313`, earlier the same day, and sections 3 to 8 are about that one. Then we read all of the code again as a stranger would, and changed what made it hard to trust or to build on:

- an [example contract](../contracts/example_lending) that lends against a proved price, and an [example of another calculation](../crates/stellar-archive/examples/count_transactions.rs) on checked ledgers
- `ledgervm` names the damaged line of a file, and `check-prices.mjs` works in folders with spaces
- a plain `cargo test` runs without Docker, and GitHub runs every check on each push
- two proofs from graphics cards, and a test that checks every proof in this repository

**No guest, no library inside a guest and no contract on testnet changed.** The image IDs, the older proofs and the bytes of the contracts are the same.

| Check of `aa52e3d` | Result |
|---|---|
| `scripts/check.sh` in Linux, on the laptop | **239 passed, 0 failed, 0 skipped**, in 65 minutes, with other work on the laptop at the same time, and "All checks passed." |
| The same on GitHub's Ubuntu 24.04, from nothing | [passed](https://github.com/aagneye/ledgerVM/actions/runs/52521450956), in 11 minutes |
| Without Docker, on GitHub's macOS 15 with Apple silicon | [passed](https://github.com/aagneye/ledgerVM/actions/runs/52521451049), in 5 minutes. These are all tests but those of the prover and the guests |
| Windows, the same tests | 213 passed, 0 failed, 0 skipped |
| Nine rules of the new code, broken on purpose one at a time | eight were noticed. The ninth, an oracle in another currency, got a test |

## 3. Linux, from nothing

Sections 3 to 8 are about the first freeze, `ff12313`.

A new clone of that commit, an empty build folder, and `./scripts/check.sh`, on Ubuntu 24.04 in WSL2:

| Check | Result |
|---|---|
| `scripts/check.sh`: format, lints, all tests, contracts, and the second price program | **230 passed, 0 failed, 0 skipped**, in 15 min 1 s, and "All checks passed." |
| Three guests, built in their pinned container | the three recorded image IDs |
| All six proofs | `VALID` |

The tests of every earlier milestone are part of this run.

## 4. Windows, from GitHub

A new clone of the same commit from GitHub, with empty build folders, at the same time as the run in Linux. Guests cannot be built on Windows, so this is everything but them:

| Check | Result |
|---|---|
| `./scripts/demo.sh local`, the first time, with everything to compile | every answer as expected, in 8 min 1 s |
| The same once more | the same, in 21 s |
| The README's command on the proof of Milestone 8 | `VALID` |
| The other five real proofs | `VALID` |
| Six copies of that proof, each with one digit of the seal or the journal changed | all `REFUSED` |
| `check-prices.mjs --saved`: prices worked out a second time without the Rust code | the same prices and digests, for all three sets of ledgers |
| Tests of the libraries and of `ledgervm` | 135 passed, 0 failed, 0 skipped |
| Tests of the contracts | 59 passed, 0 failed, 0 skipped |
| The contracts, built with `cargo build` | the recorded bytes |

## 5. Every proof and program

**Guests.** Built again in Linux, the same as in `methods`:

| Guest | Image ID |
|---|---|
| Milestone 1 and 2 | `53659d212f5a1d589a5bfa56b31b9540778c9cfe4cffcc4303a86249000827e0` |
| Milestone 4, ledgers | `f43dff7c472aa46bd00ac2106e928181852d1b175658e392f840914797af83a8` |
| Milestone 5, prices | `e70c5bca23e571e18a138f2b9c3b50d21af462ec499782ccf82d8e41263d0ddc` |

**Proofs,** by SHA-256:

| File in `proofs` | SHA-256 |
|---|---|
| `milestone-2/proof.json` | `3310fc8b714ab4d551cf0caf5abdbb5dcbe97e7ccf07372b1546f134dd24645e` |
| `milestone-2/second-proof.json` | `052429155c747e245d6180988a78b320ed5a1aff1979d5106f99d213d0a73e2e` |
| `milestone-6/testnet-6473657-6473660/stark.json` | `ae5927b69c669601d81d72718f1c14d4ecca9621acf58fa6570677a695fc1237` |
| `milestone-6/testnet-6473657-6473660/proof.json` | `aba57e298587cb3c5b7453e7afea31b94214224b0e9f27f8735332bc90024a90` |
| `milestone-8/testnet-6497651-6497662/stark.json` | `c503875426de0af5acd43b4461cb9d1a9cef6e12c17a6659d9c2e2c7105f3f1a` |
| `milestone-8/testnet-6497651-6497662/proof.json` | `807fb846a85fa09e6cf79b0a61c5a3e52b333170a96618e2be37084ed6dfe3fb` |

**Contracts.** Their code was fetched from Stellar's testnet again on 29 December 2026 and compared with ours:

| On testnet | SHA-256 of its code | The same as |
|---|---|---|
| `CCMTRIA7…`, the first contract, Milestone 3 | `4f962fcb71cb6b499ca646e1111212e69a75ce0771835d9a8465750f9ab0906d` | `cargo build` |
| `CAVDVLHD…`, its verifier | `63170fafee02e6cded84ae8421e0c2368de8daadb93408171c3c80b0816c6e46` | `cargo build` |
| `CALNNMIL…`, the price contract | `d19796ba1b1bcfd8b556c66e2929d574053779c51df7f982590531d1e94c9b62` | `stellar contract build` |
| `CA2OE3AH…`, the same contract with Milestone 8's proof | `d19796ba1b1bcfd8b556c66e2929d574053779c51df7f982590531d1e94c9b62` | `stellar contract build` |
| `CCGMB7LC…` and `CACIYXDY…`, their verifiers | `cc4354b414abb1fcbb67d0493d428ea736293095f4df3675173915855532c1b6` | `stellar contract build` |

The two ways to build give different bytes, because `cargo build` leaves the path of the folder inside.

**Nothing old was changed.** We compared the proofs and image ID of Milestone 2, both contracts of Milestone 3, and the programs of the guests with the commits that closed those milestones. Three things were added, and nothing that was there is different:

- the second proof of Milestone 2, added in Milestone 3
- one more test for the first contract, in Milestone 4. The contract itself is the same, byte for byte
- the proof of Milestone 8

## 6. The commands in the documents

| Document | Command | Where it ran on this commit, or before |
|---|---|---|
| README | `demo.sh local`, `ledgervm verify`, `check-prices.mjs` | Windows, section 4 |
| README, guest-build.md | `check.sh` | Linux, section 3 |
| README, guest-build.md | `setup-linux.sh` | an empty `ubuntu:24.04`, in [Milestone 9](milestone-9.md#9-tests). Unchanged since |
| README | `demo.sh` on Stellar's testnet | after the freeze, with the same code, in 64 s: every answer as expected. [`950797e5…`](https://stellar.expert/explorer/testnet/tx/950797e5241f3e5be4d0e3d5d3abab9a27f02e4e19d763811b32c505aeff4b5d) is the accepted proof |
| end-to-end.md | `fetch-ledgers.sh`, `prove-prices.sh` | Linux, at `6f2c8de`, in [Milestone 8](milestone-8.md#2-the-run). Unchanged since |
| test-data | `fetch-test-data.sh` | Windows, [Milestone 8](milestone-8.md#8-tests) |
| price-consumer.md | reading the price on testnet | Windows: the price of Milestone 8's proof |

## 7. The twelve requirements

| # | Requirement | Evidence | Status |
|---|---|---|---|
| 1 | Clean build | sections 3 and 4, from empty folders | PASS |
| 2 | Complete test suite | 230 passed, 0 failed, 0 skipped | PASS |
| 3 | All suites of earlier milestones | in the same run | PASS |
| 4 | Real ledgers | 20 real ledgers of testnet and mainnet, in the same tests | PASS |
| 5 | Checking the proofs | all six, on both systems | PASS |
| 6 | Contracts: build and tests | sections 3 to 5 | PASS |
| 7 | The whole way | from a real proof to a price in a contract, in section 4. From the ledgers to the proof, in [Milestone 8](milestone-8.md) | PASS |
| 8 | Attacks | part of the tests, and the changed proofs in section 4 | PASS |
| 9 | Other systems, where there are any | Linux and Windows. A Mac for the second freeze, but not the guests and the prover | PASS |
| 10 | Repeating it from the documents | section 6 | PASS |
| 11 | Artifacts unchanged | section 5 | PASS |
| 12 | Libraries and security | section 8 | PASS |

## 8. Libraries and advisories

All 620 package versions in the seven lockfiles were looked up again at osv.dev today, and the advisories of RISC Zero, Soroban's SDK and environment, Stellar Core and Nethermind's verifier on GitHub. Nothing is new since [security.md](../docs/security.md#known-faults-in-the-libraries), which names each known fault and why it does not matter here.

## 9. Commands to repeat this

```bash
git clone https://github.com/aagneye/ledgerVM.git && cd ledgerVM
./scripts/setup-linux.sh && ./scripts/check.sh
git diff --name-only aa52e3d..HEAD | grep -vE '\.(md|svg|png)$'   # prints nothing
```

## 10. Limitations

- **One laptop.** Linux and Windows ran on the same machine. No Mac has built the guests. Later the same day a second computer checked everything, the [Azure server](milestone-6.md#on-the-azure-server) with Ubuntu 22.04: a new clone of `3e36c54`, which has the frozen code, empty build folders, `./scripts/check.sh`, **230 passed, 0 failed, 0 skipped**, "All checks passed.", in 6 minutes. The three guests had the recorded image IDs.
- The clone for Linux came from the same laptop, at the commit that is on GitHub. The Windows one came from GitHub itself.
- No proof was made again for the freeze. The committed ones were checked.
- Nobody outside the project has audited it.

## 11. Against the hackathon's four criteria

- **Working product.** One command builds and tests all of it from nothing. The demo runs on Stellar's testnet.
- **Innovation.** Nothing new in this milestone.
- **Market fit.** Nothing new in this milestone.
- **Code quality.** Every image ID and every contract is built again and compared with the recorded one.

## 12. What Milestone 12 needs

1. The final README, the notes for the judges and the licence pages, each claim checked against this commit.
2. Making the repository public. That happened later the same day.
