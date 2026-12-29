# Milestone 7: a contract that keeps proved prices

29 December 2026. Goal from the brief: a second Soroban contract that stores the prices of Milestone 5, but only with a proof, and only if they keep every limit that was set when the contract was created. The contract from Milestone 3 stays as it is.

## 1. Verdict: PASS

## 2. What it does

`contracts/price_consumer`. Anyone may send it a proof and a journal. It checks the journal first, because that is cheap, and asks the verifier last. [price-consumer.md](../docs/price-consumer.md) has all checks, error codes and settings, with a reason for each.

| Asked for in the brief | How | Status |
|---|---|---|
| Accepts the journal of Milestone 5 | Reads it with the same code the guest writes it with, `crates/price-journal` | PASS |
| The expected image ID | Fixed at creation, and given to the verifier with every proof | PASS |
| Network identity | Compared, `WrongNetwork` | PASS |
| The hash of the validators' quorum set | Compared, `WrongQuorumSet` | PASS |
| Assets and what the numbers mean | All 48 bytes of both assets compared. Fixed decimals: 14. The rounding rule is part of version 2 of the journal | PASS |
| Other versions and malformed journals | `WrongLength`, `WrongVersion`, `WrongDecimals` | PASS |
| Invalid proofs | `InvalidProof`, also if the verifier stops, answers strangely or does not exist | PASS |
| Duplicates and replays | `AlreadyAccepted` for the same journal, `NotNewer` for one that ends no later than the last | PASS |
| Invalid settings | Refused when the contract is created: seven error codes | PASS |
| Outdated settings | Prices of new validators or a new program are refused, the last price gets too old, and reading it fails. The document says how to replace the contract | PASS |
| Safe storage | Written only after every check, kept for at least 30 days. A refused price leaves storage and events untouched, and a test compares both after every refusal | PASS |

All ten kinds of test the brief lists are there: section 6 has them by file, and section 3 those with the real proof. The deployment is prepared but not done: [price-consumer.md](../docs/price-consumer.md#creating-one) has the commands. What the contract costs to use is measured in Milestone 8, on a real node.

Two things that Milestone 5's report asked for:

- **A tiny trade can set the TWAP of a quiet moment.** The contract refuses a TWAP too far from the VWAP. The test uses what such a trade did to the average in Milestone 5's tests: a TWAP of 0.625 where everybody else traded at 0.25.
- **A price can be older than its end suggests.** The contract counts the age from the start of the average, both when it takes a price and when somebody reads it.

It also answers [SEP-40](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0040.md), Stellar's standard interface for prices, so a lending contract can read it without being changed. That was not in the brief.

There is no admin and no upgrade. Whoever could change a setting could make up prices.

## 3. The real proof

The tests run Nethermind's verifier with the settings of RISC Zero 3.2.0, the same code as on testnet, on [Milestone 6's proof](../proofs/milestone-6/testnet-6473657-6473660/proof.json):

| Sent | Answer |
|---|---|
| The proof and its journal | accepted. The stored TWAP, VWAP, ledger and digest are those of Milestone 5's run |
| The same again | `AlreadyAccepted`, and the price is unchanged |
| The journal with one bit changed, in each of its 292 bytes | refused, every time. More than 50 of them only by the proof itself, among them the last digit of the price |
| The proof with one bit changed, in each of its 256 bytes | `InvalidProof`, every time |
| The proof with one of the two highest bits changed in each of its eight numbers | `InvalidProof`, every time. RISC Zero's own checker ignores some of these |
| The proof labelled for RISC Zero 3.1.0, whose proofs can be forged | `WrongSelector` |
| The real proof of another program, from Milestone 2 | `WrongLength`, and with a price journal `InvalidProof` |

## 4. Commits

The work began after `b8b532d`, the end of Milestone 6's code.

| Commit | What |
|---|---|
| `323889c` | the contract and its tests |
| `d4360a3` | its document, and what changed in `docs/prices.md` and `docs/trust-model.md` |

New files: `contracts/price_consumer` (`Cargo.toml`, `src/lib.rs`, `tests/create.rs`, `read.rs`, `real_proof.rs`, `submit.rs`, `common/mod.rs`), `docs/price-consumer.md`. Changed: `contracts/Cargo.toml`, `contracts/Cargo.lock`, `docs/prices.md`, `docs/trust-model.md`, `scripts/check.sh`. **Not changed:** `contracts/consumer_twap`, `contracts/groth16-verifier`, and everything the guests use.

## 5. The files a deployment would use

| Contract | SHA-256, built on this laptop | Bytes |
|---|---|---|
| `price_consumer` | `92449af29276d73c3e968fe55b7839514bf905cefac0993338c30156d97d8be6` | 42,189 |
| `groth16_verifier` | `63170fafee02e6cded84ae8421e0c2368de8daadb93408171c3c80b0816c6e46`, the one on testnet | 27,116 |
| `consumer_twap` | `4f962fcb71cb6b499ca646e1111212e69a75ce0771835d9a8465750f9ab0906d`, the one on testnet | 14,585 |

These come from `cargo build` for the whole `contracts` folder, on Windows. That is how the two contracts on testnet were built, and they still come out byte for byte the same. `cargo build` writes the path of Cargo's folder into the files, so on another computer they differ.

For a new deployment, `stellar contract build --manifest-path contracts/Cargo.toml --locked` is better: it leaves the path out. We ran it in two folders and got the same files:

| Contract | SHA-256 with `stellar contract build` (CLI 30.1.0) | Bytes |
|---|---|---|
| `price_consumer` | `d19796ba1b1bcfd8b556c66e2929d574053779c51df7f982590531d1e94c9b62` | 27,812 |
| `groth16_verifier` | `cc4354b414abb1fcbb67d0493d428ea736293095f4df3675173915855532c1b6` | 16,807 |
| `consumer_twap` | `7bae2341bcae6b0a0d99af686376d61956acd54c85cc7d85db6755b4ce08ea46` | 9,713 |

**Nothing has been put on a public network.**

## 6. Tests

`cargo test --locked` in `contracts`, on Windows, at commit `6f2c8de`: **59 passed, 0 failed, 0 skipped.** 38 of them are about the new contract:

| Tests | What they try | Passed |
|---|---|---|
| `tests/create.rs` | Settings that switch a check off, wrong assets, zero hashes, limits on both sides of each boundary | 6 |
| `tests/submit.rs` | Every check of a price, one at a time, repeats, older prices, prices from the future, a verifier that stops or answers oddly, numbers at the limits, and that a refused price changes nothing | 19 |
| `tests/read.rs` | Reading a price that is fresh, old or missing, and all of SEP-40 | 11 |
| `tests/real_proof.rs` | The real proof of Milestone 6 with the real verifier, and more than 500 changed copies | 2 |

The same tests ran on Linux, in the full check named in [Milestone 6's report](milestone-6.md#8-tests). Clippy finds nothing.

**Would the tests notice a mistake?** Rules in the contract were broken on purpose, one at a time, and the tests were run on each copy: all 68 were noticed.

## 7. Regression

- The 17 tests of `consumer_twap` and the 4 of the verifier still pass.
- Both contracts still compile to the bytes that are on testnet: the hashes in section 5 were compared again at `6f2c8de`.
- The three image IDs, and all proofs, are unchanged. Nothing they depend on was touched.

## 8. Limitations

- **Not on any public network when this was written.** It has been [on testnet](../docs/price-consumer.md#one-on-testnet) since later that day. [price-consumer.md](../docs/price-consumer.md#creating-one) has the commands.
- **Prices can be held up.** Somebody can replace a price with a valid one that began earlier and gets too old sooner. That costs one proof each time, and gives no false price.
- **The suggested limits come from eight days of one market.** They have to be chosen again for each pair.
- **If enough validators' keys leak,** invented prices pass, and nobody can switch the contract off.
- **BN254 and the setup key:** as in [proving.md](../docs/proving.md#limits). Do not protect real money with this.
- Nobody outside the project has audited it.

## 9. Reproduction

```bash
cd contracts
cargo test --locked -p price-consumer
```

On Windows with the GNU toolchain, linking a debug build fails with "export ordinal too large", because a Windows library cannot export that many names. This helps:

```bash
RUSTFLAGS="-C link-arg=-Wl,--exclude-all-symbols" cargo test --locked -p price-consumer
```

## 10. For the four scores

Only what can be checked in the repository:

- **Working product.** A contract that takes a real proof of a real price and refuses everything else we tried.
- **Innovation.** The price on Stellar comes with a proof that goes back to the validators' signatures. The contract trusts no price server and no key of ours.
- **Market fit.** Lending protocols on Stellar read prices through SEP-40. This contract answers it.
- **Code quality.** One decoder for guest and contract, a name for each refusal, no admin, and 68 deliberate mistakes that the tests all notice.

## 11. What Milestone 8 needs

1. The settings of a contract, printed from this repository and not from a proof.
2. A Stellar network on which the whole way can be run without the owner's yes: a local one.
3. Permission before anything goes to testnet.
