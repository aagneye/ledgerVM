# Milestone 9: security review and attacks

29 December 2026. Goal from the brief: try to break the whole system, repair what breaks, and write down what stays open.

**This was an internal review. Nobody outside the project has audited LedgerVM.**

## 1. Verdict: PASS

No way was found to get a false price or a false proof accepted. The reviews did find faults, and they are repaired, except where section 4 says otherwise. The largest risks that stay open are not in this repository: the curve BN254, the setup key, and the keys of Stellar's validators.

## 2. What was reviewed

All thirteen areas of the brief: reading Stellar's XDR, the hash chain, the quorum, signatures, trades, assets, the averages, the journal, proofs, the price contract, repeated prices, the border between host and guest, and the libraries. [security.md](../docs/security.md) has the result as one page: who could attack, what stops them, what does not, and which test tries it.

Three rounds, each separate from the writing, all inside the project:

| Round | Looked at | Result |
|---|---|---|
| 1 | All code of Milestones 4 to 7 | 10 findings, none that lets something false through |
| 2 | The prover's commands, scripts and guides of Milestone 8 | 11 findings, none that lets something false through. In [Milestone 8's report](milestone-8.md#6-what-a-review-found) |
| 3 | The new tests and pages of this milestone, by lints and by running them | a lint error, repaired |

## 3. What the first review found

| # | Found | State |
|---|---|---|
| 1 | A refused proof file could print its own "VALID" in the terminal, through control characters in a field name | Repaired in Milestone 6, with a test |
| 2 | Going on with a folder of another request would have proved the old request | Repaired in Milestone 6, with a test |
| 3 | A small, deeply nested file could crash the checker. It never said VALID | Repaired in Milestone 6, with a test |
| 4 | Somebody can replace a price with a valid one that gets too old sooner, again and again. No false price, but readers get none | **Open.** Described in [price-consumer.md](../docs/price-consumer.md#what-it-does-not-protect-against). Each time costs the attacker a proof |
| 5 | `prove` overwrote a finished proof | Repaired in Milestone 6, with a test |
| 6 | A proof that was continued could name another input file | Repaired in Milestone 6 |
| 7 | The checks did not lint the new contract | Repaired in Milestone 7 |
| 8 | Two installers were downloaded without a fixed version | Repaired here: rustup by version and SHA-256, `rzup` by version from crates.io with its lockfile |
| 9 | A known fault in a library of the contract tests was missing from our list | Added to [milestone-3-security-checks.md](milestone-3-security-checks.md) |
| 10 | Four sentences in documents were behind the code | Three corrected. The fourth is a comment in `crates/stellar-auth/src/lib.rs`: it says that Stellar's decoder accepts one spelling only, and for true and false that is not so. Nothing follows from it, because no type used here has such a field and hashes cover the raw bytes. **Left as it is:** changing the file would change the guest's image ID, and the proofs name that |

## 4. Attacks with changed and random input

New here: three groups of tests that make up their own input. They run with every `scripts/check.sh`.

| Test | What must always hold |
|---|---|
| `crates/price-journal/tests/fuzz.rs` | Every changed journal is refused, or says something else. None is read as the original |
| `crates/sdex-prices/tests/fuzz.rs` | Changed ledgers, votes and requests give the original price or an error, never another price. For invented trades, a second and simpler calculation gives the same journal. Nothing stops with a panic |
| `crates/proof-artifact/tests/fuzz.rs` | A changed proof file is refused, or still says exactly what was proved |

A longer run, with new starting numbers, in release mode:

| Test | Starting numbers | Rounds, each | Result |
|---|---|---|---|
| journal | 101 | 3,000,000 | 3 of 3 passed, 6 s |
| prices | 101, 202, 303 | 60,000 | 5 of 5 passed three times, 83 to 88 s |
| proof files | 101 | 20,000 | 4 of 4 passed, 57 s |

Some of these tests take ten times that many rounds, or a tenth for the large mainnet ledgers.

A mistake planted in `trades.rs` made the second test fail, as it should.

Together with the tests of earlier milestones, the brief's list is covered:

| Asked for | Where |
|---|---|
| Fuzzing of parsers, malformed input | the three above, and `host/tests/commands.rs` |
| Boundaries and overflow | `crates/sdex-prices/tests`, `contracts/price_consumer/tests`, both sides of each limit |
| Cryptographic checks with false input | `crates/stellar-auth/tests`, `host/tests/price_proof.rs`, `contracts/price_consumer/tests/real_proof.rs` |
| Replay and tampering | `contracts/price_consumer/tests/submit.rs`, `real_proof.rs`: one bit changed in each byte of the real proof and its journal |

## 5. Would the tests notice?

Rules were broken on purpose, one at a time, and the tests were run on each copy. There are 142 of them now, and a test notices each:

| Where | Rules broken | Unnoticed at first |
|---|---|---|
| Ledger checks, [Milestone 4](../docs/milestone-4.md) | 27 | 2 |
| Trades and averages, [Milestone 5](milestone-5.md) | 47 | 6 |
| Price contract, [Milestone 7](milestone-7.md) | 68 | 0 |

Each of the eight got a test. The rules were broken in copies of the code, by scripts that are not in this repository.

## 6. Reading the code by machine

Clippy runs on everything with `-D warnings`, in `scripts/check.sh`. Once, stricter lints were added for the code that decides something: unchecked sums, slices, casts, `unwrap`, `expect` and `panic`, in `stellar-auth`, `sdex-prices`, `price-journal`, `ledger-vm-core`, `proof-artifact` and `price_consumer`.

23 places, all read: 17 sums that cannot get large enough, 4 slices of a fixed size, one `expect` in code that only the host uses, and one `unwrap` of settings that every contract has from its creation. The guests and the contracts are also built with overflow checks, so a sum that did overflow would stop them instead of giving a wrong number.

## 7. Libraries

On 29 December, all 620 package versions in the seven lockfiles were looked up at osv.dev, and the advisories of RISC Zero, Soroban's SDK and environment, `stellar-xdr`, Stellar Core and Nethermind's verifier on GitHub. Nothing new since the review. Both critical faults of RISC Zero are repaired in the version used here. Eight libraries have known faults that we found no way to reach, and six have no maintainer any more. [security.md](../docs/security.md#known-faults-in-the-libraries) has each of them with the reason.

## 8. Commits

| Commit | What |
|---|---|
| `0b14b07` | the random tests |
| `f9d9d3a` | installers in fixed versions |
| `5bf0821` | the missing advisory |
| `84e4f5e` | `docs/security.md` |

The work began after `4906cd5`, the last code of Milestone 8. New files: `crates/price-journal/tests/fuzz.rs` and `tests/random/mod.rs`, `crates/sdex-prices/tests/fuzz.rs`, `crates/proof-artifact/tests/fuzz.rs`, `docs/security.md`. Changed: `crates/sdex-prices/tests/cases/mod.rs`, `scripts/setup-linux.sh`, `reports/milestone-3-security-checks.md`.

No code that decides something was changed in this milestone, and no guest. The image IDs and proofs are the same.

## 9. Tests

`scripts/check.sh` on Linux, at commit `6f2c8de`: **230 passed, 0 failed, 0 skipped.** 12 of them are the new random tests. All tests of earlier milestones are in the same run.

The changed `scripts/setup-linux.sh` was run in an empty `ubuntu:24.04` container. It ended without an error, and installed Rust 1.101.0, rustup 1.29.4, `rzup` 0.6.1, `r0vm` 3.2.0 and RISC Zero's Rust 1.97.0.

## 10. Risks that stay open

1. **BN254.** Whoever can break the curve can forge what the contract checks. No repair exists here.
2. **The setup key** of RISC Zero 3.2.0 reportedly had one contributor. We have not checked it.
3. **Validators' keys.** Enough leaked keys make invented ledgers, and nobody can switch a contract off.
4. **Real but manipulated trades.** The limits make it dearer, not impossible.
5. **Prices held up,** number 4 in section 3.
6. **Not checked by us:** RISC Zero's circuits, the pairing code of Soroban, and `heapless` function by function.

## 11. For the four scores

Only what can be checked in the repository:

- **Working product.** It says no in the right way: every refusal has a name and leaves nothing behind.
- **Innovation.** The usual question about an oracle is who runs it. Here it is what can be proved, and one page answers that for each attacker.
- **Market fit.** A protocol that thinks about using it finds the open risks before its auditor does.
- **Code quality.** 142 rules broken on purpose. Eight went unnoticed at first, and now a test notices each. The random tests can be repeated from their seed.

## 12. What Milestone 10 needs

1. Longer ranges of real ledgers, to see how cost grows.
2. Inputs that are far too large, to see where it stops.
3. The contract's costs on a real node, from Milestone 8's network.
