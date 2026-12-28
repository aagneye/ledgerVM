# Milestone 3: final security checks

Checked on 2026-12-28, starting from commit `a8126a2`.

**Verdict: PASS.** All three checks are verified.

| Check | Result |
|---|---|
| 1. BN254 control ID | The value and its byte order are right. New tests notice a wrong one |
| 2. Nethermind issue #22 | We do not use the code it is about. No test found an invalid proof that is accepted |
| 3. `soroban-sdk` 25.3.2 | Compatible, so it stays. The lockfile rebuilds the deployed contracts |

No contract, setting, dependency or proof was changed. Nothing was deployed and no transaction was sent. These are our own checks, not an audit.

## 1. BN254 control ID

| Source | Value |
|---|---|
| RISC Zero 3.2.0, [`control_id.rs`](https://github.com/risc0/risc0/blob/v3.2.0/risc0/circuit/recursion/src/control_id.rs) | `1b90cf3d85c89ffd1c5f66fa9749337ac1993615888ba7f92b0cb59a01369706` |
| RISC Zero 3.2.0 for Ethereum, [`ControlID.sol`](https://github.com/risc0/risc0-ethereum/blob/v3.2.0/contracts/src/groth16/ControlID.sol) | `069736019ab50c2bf9a78b88153699c17a334997fa665f1cfd9fc8853dcf901b` |
| **Ours**, [`parameters.json`](../contracts/groth16-verifier/parameters.json) | `069736019ab50c2bf9a78b88153699c17a334997fa665f1cfd9fc8853dcf901b` |
| RISC Zero 3.0.0, [`control_id.rs`](https://github.com/risc0/risc0/blob/v3.0.0/risc0/circuit/recursion/src/control_id.rs) | `c07a65145c3cb48b6101962ea607a4dd93c753bb26975cb47feb00d3666e4404` |
| Nethermind at `e8ff6ea`, [`parameters.json`](https://github.com/NethermindEth/stellar-risc0-verifier/blob/e8ff6ea202db195352c0141ecc533ff649393fe4/contracts/groth16-verifier/parameters.json), made for 3.0.0 | `04446e66d300eb7fb45c9726bb53c793dda407a62e9601618bb43c5c14657ac0` |

- **Ours matches.** It is RISC Zero 3.2.0's value with its bytes reversed, and equal to the one RISC Zero uses on Ethereum. Nethermind's value is RISC Zero 3.0.0's, reversed in the same way. It differs from ours only because the release does.
- **Reversed is the right order for this file.** RISC Zero's own verifier reverses the ID before reading it as a number (`risc0-groth16` 3.0.7, `src/verifier.rs:104`). The contract reads the setting as it stands (`src/lib.rs:241`). Only the selector is worked out from the original order, and `build.rs:154` turns the value back for that.
- **A mistake would not be obvious.** Both orders are valid numbers for the curve, so only a comparison or a real proof shows which is right.

New tests:

- `a_control_id_in_the_wrong_byte_order_is_noticed` compares the setting with the constant in RISC Zero's library. It also checks that the other order gives another selector.
- `a_proof_needs_the_control_id_read_from_its_last_byte` gives the contract the real proof with both orders. It answers `true` to ours and `false` to the other.

To see whether the tests notice a mistake, the setting was changed in a scratch copy:

| `bn254_control_id` changed to | Selector | Settings tests (2) | Our contract's tests (16) | Nethermind's tests (4) |
|---|---|---|---|---|
| RISC Zero's own order | `16924a1b` | 2 fail | 8 fail | 3 fail |
| the same, with `build.rs` changed to keep the selector right | `2f34b762` | 2 fail | 8 fail | 3 fail |
| the value of RISC Zero 3.0.0 | `217650dd` | 2 fail | 8 fail | 3 fail |

One of the two settings tests is from Milestone 3, so a reversed value was already noticed before this check.

## 2. Nethermind issue #22

[The issue](https://github.com/NethermindEth/stellar-risc0-verifier/issues/22) is about Nethermind's router and emergency stop, two contracts that sit in front of the verifier. It says they drop the verifier's answer. It was closed as completed on 2026-04-23.

| Part | In the commit we use (`e8ff6ea`) |
|---|---|
| 1. The router's `verify` returns "yes" without looking at the answer | not changed |
| 2. The router's `verify_integrity` does the same. So do both functions in the emergency stop | not changed |
| 3. `estop_with_receipt` ignores the answer, then switches the verifier off for good | changed: it now looks at the answer |

### Does it affect us?

No. Our contract calls the Groth16 verifier directly, on testnet too: its `verifier` function returns `CAVDVLHDAO7R2XP3THQMZ6TXKYU7WT7PWQKDKB4R36MISEYLA2WY75IM`. The repository has no router and no emergency stop. The verifier's own code (`src/lib.rs`, `src/types.rs`, `build.rs`) is identical to Nethermind's, by Git's file hashes.

### Can an invalid proof pass for a valid one?

Not in anything we tried. Our contract records a journal only if the verifier returns normally with its plain "yes", which is an empty answer:

| The verifier | Our contract |
|---|---|
| returns nothing (its "yes") | records the journal |
| returns `false`, or even `true` | `InvalidProof`, nothing recorded |
| returns an error our contract does not know | `InvalidProof`, nothing recorded |
| stops | `InvalidProof`, nothing recorded |
| does not exist | `InvalidProof`, nothing recorded |
| runs out of budget, at 1%, 25%, 50%, 75%, 90% and 99% of what the check needs | the whole call fails, nothing recorded |

So errors and stops both reach our contract, and both mean "no". The new test `records_only_when_the_verifier_says_a_plain_yes` covers all but the last line, which was a single run.

The other new test, `no_way_to_ask_the_verifier_accepts_a_fake`, tries five fakes on each of the verifier's three functions. One of them, `verify_proof`, answers `false` to a wrong proof instead of an error, so a caller has to read that answer. We do not call it.

The deployed contracts were asked as well. These were simulations (`--send no`), near ledger 6,483,857:

| Question | Answer |
|---|---|
| Verifier: the real proof | accepted |
| Verifier: one bit changed in A or in C | the network stops the call, `Error(Crypto, InvalidInput)` |
| Verifier: A and C swapped, another program, another result | `InvalidProof` (0) |
| Verifier: the selector of RISC Zero 3.0.0 | `InvalidSelector` (3) |
| Our contract: the real proof a second time | `AlreadyAccepted` (3) |
| Our contract: the real proof with another result | `InvalidProof` (2) |

### Would our tests notice this bug?

Yes. Each line is a scratch copy with one fault:

| Fault | Our contract's tests that fail (of 16) | Nethermind's tests that fail (of 4) |
|---|---|---|
| Our contract drops the verifier's answer, as in the issue | 7 | 0 |
| Our contract accepts any answer that is not an error | 1, a new one | 0 |
| Our contract refuses only errors it has a name for | 3 | 0 |
| The verifier's `verify` drops the result | 6 | 0 |
| The verifier's `verify_integrity` takes `false` for "yes" | 5 | 0 |
| The verifier's `verify_proof` always says "yes" | 6 | 0 |

The last column matters for the last three lines. Nethermind's four tests use only valid proofs, so they pass even with a verifier that accepts everything. Our tests are the ones that guard this.

### Is it fixed upstream?

We do not claim that it is. We ran Nethermind's router and emergency stop in a scratch copy, with our settings and our real proof:

| Nethermind's code | A bad proof sent to `estop_with_receipt` | Their 8 emergency-stop tests |
|---|---|---|
| as it is | refused | pass |
| without their fix for part 3 | refused | pass |
| changed so that the verifier's error comes back as a value | refused | pass |
| the same, without their fix | **accepted: the verifier is switched off for good** | pass |

- As it is, the code is safe. Router and emergency stop accepted the real proof and refused nine fakes, through both functions. The reason is that the SDK's client stops the call when the verifier reports an error. Neither contract looks at the answer itself.
- The fix for part 3 works, but today it is a second lock behind that one. It is needed as soon as someone makes parts 1 and 2 return errors, as the issue warns.
- Their test for the fix passes without the fix. It uses a claim digest that an earlier line already refuses.

If we ever add the router or the emergency stop, this has to be looked at again.

## 3. `soroban-sdk` 25.3.2

| Question | Finding |
|---|---|
| Versions in use | Only 25.3.2, for both contracts and Nethermind's interface crate. It is the newest 25.x |
| Nethermind's verifier | Their unchanged verifier (our commit `956ce95`) builds with it and passes its 4 tests. Their own lockfile has 25.3.0 |
| RISC Zero | The real 3.2.0 proof is accepted and fakes are refused, in the tests and on testnet |
| Stellar testnet | Runs protocol 30. Both deployed contracts name 25.3.2 as their SDK (`rssdkver`) and use protocol 25's interface, which still works there |
| `stellar-xdr` | Exactly **25.0.0**. The SDK requires `=25.0.0`, so the fixed 25.0.1 cannot be chosen |

### Known advisories

All 221 crates.io packages in `contracts/Cargo.lock` were looked up on osv.dev:

| Package | Advisory | Where it is used | Effect here |
|---|---|---|---|
| `soroban-sdk` 25.3.2 | CVE-2026-32322 ([GHSA-x2hw-px52-wp4m](https://github.com/advisories/GHSA-x2hw-px52-wp4m)), fixed in 25.3.0 | both contracts | None, the fix is in. Tried: 1 and "the field's size plus 1" now compare as equal, for BN254 and BLS12-381 |
| `stellar-xdr` 25.0.0 | CVE-2026-29795 ([GHSA-x57h-xx53-v53w](https://github.com/stellar/rs-stellar-xdr/security/advisories/GHSA-x57h-xx53-v53w)), moderate, fixed in 25.0.1 | build tools and tests | None found. The fault is in turning text into a string with a length limit. In the SDK only the loading of saved test snapshots gets there, and our tests load none |
| `stellar-xdr` 25.0.0 | [GHSA-3xhm-p452-9wjh](https://github.com/stellar/rs-stellar-xdr/security/advisories/GHSA-3xhm-p452-9wjh), fixed in 28.0.1. Added on 29 December 2026: it is not on osv.dev, so it was missed here | build tools and tests | None found. Lists read from JSON can be longer than allowed. As above, only saved test snapshots get there |
| `soroban-env-host` 25.2.2 | GHSA-pm4j-7r4q-ccg8, low, fixed in 26.0.0 | tests | None on the network, which runs protocol 30 |
| `heapless` 0.8.0 | RUSTSEC-2026-0574 to 0582 | the SDK | None found, see below |
| `curve25519-dalek` 4.1.4, `crypto-bigint` 0.5.5 | RUSTSEC-2026-0620, RUSTSEC-2026-0387 | tests | None on the network |
| `chrono`, `derivative`, `paste` | no longer maintained | tests and build tools | No fault is listed |

The compiled contracts contain no function from `stellar-xdr` or `heapless`. This was read from the list of function names in a build that keeps them.

### Is the lockfile reproducible?

Yes. The repository was cloned from GitHub and built with an empty Cargo folder:

- `cargo fetch --locked` and the build succeed, and `Cargo.lock` stays as it is. No package has been withdrawn, and every checksum matches crates.io.
- The two contracts come out **byte for byte as deployed** if Cargo's folder has the same path as on the laptop that deployed them (`63170faf…6c6e46` and `4f962fcb…b0906d`).
- With another path the files differ. `cargo build` writes the path of the SDK's source into them, for error messages. Nothing else causes the difference: with that path written the same way, the files are identical.
- `stellar contract build` leaves the path out. It gave the same two files from both folders. For a future deployment it is the better choice, because then anyone can compare the files. The contracts on testnet do not need to be replaced for this.

**Decision: keep 25.3.2.**

## 4. Files changed

| File | Change |
|---|---|
| `crates/proof-artifact/tests/contract_settings.rs` | one new test |
| `contracts/consumer_twap/tests/submit.rs` | two new tests, and one that now covers six kinds of answer instead of one |
| `reports/milestone-3-security-checks.md` | this report |

## 5. Commands and results

On a Windows laptop with Rust 1.101.0:

| Command | Result |
|---|---|
| `cargo test --locked` in `contracts/` | 20 passed: 16 for our contract, 4 of Nethermind's |
| `cargo test --locked -p ledger-vm-core -p proof-artifact -p ledgervm` | 23 passed |
| `cargo clippy -p consumer-twap --all-targets --no-deps --locked -- -D warnings` in `contracts/` | no warnings |
| `cargo clippy --locked -p ledger-vm-core -p proof-artifact -p ledgervm --all-targets -- -D warnings` | no warnings |
| `cargo fmt --all --check`, in both places | clean |
| `cargo build --release --locked --target wasm32v1-none` in `contracts/` | the same files as on testnet |
| `stellar contract invoke --network testnet --send no …` | the answers in part 2 |

```
test a_control_id_in_the_wrong_byte_order_is_noticed ... ok
test the_contract_has_our_release_s_settings ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s

test a_proof_needs_the_control_id_read_from_its_last_byte ... ok
test no_way_to_ask_the_verifier_accepts_a_fake ... ok
test records_only_when_the_verifier_says_a_plain_yes ... ok
test refuses_a_proof_with_any_byte_changed ... ok
test the_verifier_returns_an_error_or_stops ... ok
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.14s
```

The second block leaves out the names of 11 other tests that passed.

- One run of the two settings tests failed on the real files. It had reused a program built from a faulty scratch copy, because both shared a build folder. The results above are from after the built files were deleted.
- Nethermind's router and emergency stop were built with Rust 1.93.0. Their lockfile has `ethnum` 1.5.2, which does not compile with 1.101.0. Ours has 1.5.3, which does.
- **Not run:** `scripts/check.sh`, which needs Docker, and anything on a Mac or Linux.

## 6. Remaining blockers

None for Milestone 4. Known, and accepted for now:

- Parts 1 and 2 of issue #22 are still in Nethermind's code. We do not use it.
- `stellar-xdr` stays at 25.0.0 until we move to a newer SDK line.
- The `Cargo.lock` of the proving side was not part of this check. The same lookup lists `rsa` 0.9.10, `ruzstd` 0.7.3, `tracing-subscriber` 0.2.25 and `heapless` 0.7.17 there. All four come with RISC Zero's packages. Their effect has not been examined.
- The limits in [the Milestone 3 report](../docs/milestone-3.md) still hold: the strength of BN254, the setup key, and no audit.

## 7. Verdict

**PASS — all three checks verified.**
