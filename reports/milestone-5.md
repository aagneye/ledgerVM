# Milestone 5: prices from checked ledgers

28 December 2026. Goal from the brief: take real trades of Stellar's own exchange (the SDEX) out of ledgers that the guest has checked, work out a time-weighted and a volume-weighted average price inside the guest, and publish them in a new version of the journal.

## 1. Verdict: PASS

Everything the brief asked for runs in the zkVM and was tested there. **It is a run without a proof**: the brief leaves the proof to Milestone 6. Nothing was sent to Stellar, no contract was changed, and the Azure server stayed off.

A contract must not take these prices as they are. A single tiny trade can set the TWAP of a quiet moment, at almost no cost, and the price can be older than its end time suggests. The brief rules out ignoring small trades, so the guest counts them, and the contract of Milestone 7 has to set the limits. [Section 16](#16-limitations-and-security-risks) has the details.

| | Mainnet | Testnet |
|---|---|---|
| Ledgers | 66220070 to 66220073 | 6473657 to 6473660 |
| Pair | XLM in Circle's USDC | XLM in a test USDC |
| Trades | 5 | 1 |
| TWAP | 0.11463520069854 | 0.25125630000563 |
| VWAP | 0.11463491360435 | 0.25125630000563 |
| The same trades at Horizon | yes, all 5 | yes |
| Cycles | 19,792,098 | 2,362,090 |

## 2. Commit

The work began after commit `f805a8e`, the end of Milestone 4. The code described here is commit `428c592`. After it come only documents, with this report.

## 3. Image ID

```text
e70c5bca23e571e18a138f2b9c3b50d21af462ec499782ccf82d8e41263d0ddc
```

It is recorded in [`methods/price-guest/IMAGE_ID`](../methods/price-guest/IMAGE_ID), and a test compares every build with it. Two clean builds in different folders, each with an empty build cache, gave the same ID, both on the Windows laptop. No second machine has built it yet.

The older guests are unchanged and give their old IDs:

| Guest | Milestone | Image ID |
|---|---|---|
| `methods/guest` | 1 and 2 | `53659d212f5a1d589a5bfa56b31b9540778c9cfe4cffcc4303a86249000827e0` |
| `methods/stellar-guest` | 4 | `f43dff7c472aa46bd00ac2106e928181852d1b175658e392f840914797af83a8` |
| `methods/price-guest` | 5, new | `e70c5bca23e571e18a138f2b9c3b50d21af462ec499782ccf82d8e41263d0ddc` |

## 4. Journal, version 2

292 bytes, no gaps, numbers big-endian. [prices.md](../docs/prices.md#the-journal-version-2) says why each field is there and what was left out. The code is `crates/price-journal`. Version 1 stays in `crates/ledger-vm-core`, untouched.

| Bytes | Field | Mainnet ledgers above |
|---|---|---|
| 0 to 3 | version | 2 |
| 4 to 35 | `network_id` | `7ac33997544e3175d266bd022439b22cdb16508c01163f26e5cb2a3e1045a979` |
| 36 to 67 | `quorum_set_hash` | `040355b75766e6799d1ef69ce03f114530a06d922dd64b5e885da907a453841d` |
| 68 to 99 | `checkpoint_id` | `d0456c61594371b99e8c653deda06fd00b5741b7ffa13a848b5582420b8254a7` |
| 100 to 103 | `start_ledger` | 66220070 |
| 104 to 107 | `end_ledger` | 66220073 |
| 108 to 155 | `base`: type, code, issuer | XLM (48 zeros) |
| 156 to 203 | `quote` | type 1, `USDC`, issuer `GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN` |
| 204 to 211 | `twap_start_ms` | 1798391828303 |
| 212 to 219 | `twap_end_ms` | 1798391843303 |
| 220 to 223 | `trade_count` | 5 |
| 224 to 239 | `base_volume` | 3973580, which is 0.3973580 XLM |
| 240 to 255 | `quote_volume` | 455511, which is 0.0455511 USDC |
| 256 to 271 | `twap` | 11463520069854 |
| 272 to 287 | `vwap` | 11463491360435 |
| 288 to 291 | decimals of both prices | 14 |

SHA-256 of the 292 bytes, which a proof would commit to:

| | Digest |
|---|---|
| Mainnet | `35e377394c604a15adefa00a59c214b1e65b5b228f38e6da25344559fa1ef534` |
| Testnet | `083ba95d04af9a08e86470c2d6e66da2a028f5ddc4363b93663286852e26fcd5` |

The guest, the same Rust code outside the zkVM, and a separate JavaScript program all give these bytes.

## 5. Which trades are read

A transaction's result lists every offer and pool it was matched with. Stellar calls such an entry a claim atom, and each one is one trade here. "Seen" means in the results of 64 real mainnet ledgers in a row, 66220032 to 66220095, with 13,243 transactions. A separate script counted them.

| Kind | What the guest does | Seen in real ledgers |
|---|---|---|
| `ClaimAtom::OrderBook` | reads it | yes, 547 in successful transactions |
| `ClaimAtom::LiquidityPool` | reads it | yes, 1,135 |
| `ClaimAtom::V0` | refuses the ledger, by name (`OldFill`). Stellar stopped writing it with protocol 18 | no, tested with invented results |
| `PathPaymentStrictSend` | reads it | yes |
| `PathPaymentStrictReceive` | reads it | yes |
| `ManageSellOffer` | reads it | yes |
| `ManageBuyOffer` | reads it | yes |
| `CreatePassiveSellOffer` | reads it | no trade of this kind in these ledgers, tested with invented results |
| Fee bump whose inner transaction succeeded | reads it once | yes, 4,217 transactions |
| Fee bump whose inner transaction failed | leaves it out | yes, 235 |
| Failed transaction | leaves it out, although it can list trades | yes, 1,762. Together with the 235 above they list 297 trades that never happened |
| Failed operation | leaves it out: it lists nothing | tested with invented results |
| Trades of Soroban contracts (AMMs) | **not supported** | |

The transactions themselves are not needed. An entry already has both assets, both amounts and the direction. `txSetHash`, which covers what was sent in, is used only for the validators' signatures. `txSetResultHash`, which covers what came of it, is what makes the trades trustworthy.

An asset is its type, code and issuer. In the testnet ledgers two issuers have a "USDC", and a test asks for each.

## 6. TWAP

```text
price of ledger i = floor( sum of its quote amounts × 10^14 / sum of its base amounts )
TWAP              = floor( sum of price × milliseconds it held / all those milliseconds )
```

| Question | Rule |
|---|---|
| How long does a price hold? | From when its ledger closes until the next ledger with a trade closes, or until the last ledger closes |
| Which clock? | The closing time in milliseconds (CAP-88) in each checked header |
| Several trades in one ledger | They happen at one moment, so together they give one price |
| Ledgers before the first trade | The TWAP begins at the first ledger with a trade, and the journal says when that was. A later price is never carried back: nobody knew it then |
| Ledgers without a trade after that | The last price stays |
| Trades in the last ledger | No time passes after it, so they count for the VWAP only |
| No trades, no time, or times out of order | Refused: `NoTrades`, `NoTime`, `BadCloseTime` |

For the mainnet ledgers: 0.11463585776994 for 5,000 ms and 0.11463487216284 for 10,000 ms. The plain average of the two would be 0.11463536496639, and the TWAP is 0.11463520069854.

## 7. VWAP

```text
VWAP = floor( sum of quote amounts × 10^14 / sum of base amounts )      over all trades
```

455511 × 10^14 / 3973580 = 11463491360435 and a rest, so 0.11463491360435.

Both prices have 14 decimals and are always rounded down. The VWAP is less than one unit of the last decimal too low, the TWAP less than two. All numbers are whole, in 128 bits. One that does not fit is refused (`Overflow`). There is no floating point.

## 8. The trades

Mainnet, XLM and Circle's USDC. In each one an offer sold XLM for USDC, matched by a path payment.

| Ledger | Transaction | Operation | Entry | XLM | USDC | Price, rounded down |
|---|---|---|---|---|---|---|
| 66220070 | 13 | 1 | 5 | 0.0061281 | 0.0007025 | 0.11463585776994 |
| 66220071 | 3 | 1 | 0 | 0.1078677 | 0.0123654 | 0.11463487216284 |
| 66220073 | 16 | 1 | 5 | 0.0371667 | 0.0042606 | 0.11463487476692 |
| 66220073 | 22 | 1 | 3 | 0.0230148 | 0.0026383 | 0.11463493056641 |
| 66220073 | 87 | 1 | 0 | 0.2231807 | 0.0255843 | 0.11463491242746 |

Ledger 66220072 has no trade of this pair. Testnet has one trade: ledger 6473657, transaction 7, operation 1, entry 0, 571.4483577 XLM for 143.5800000 USDC.

## 9. Comparison with Horizon

Horizon is Stellar's public data server. It is only compared with. The guest never gets anything from it.

| | Trades in the ledgers | Trades at Horizon | Difference |
|---|---|---|---|
| Mainnet, 4 ledgers (the guest's test data) | 5 | 5 | none |
| Testnet, 4 ledgers (the guest's test data) | 1 | 1 | none |
| Mainnet, 63 ledgers in a row, 66220032 to 66220094 | 206 in 45 ledgers | 206 | none |

Compared for each trade: ledger, transaction, operation, entry, pair, direction and both amounts. Horizon gives closing times in whole seconds, and they match the milliseconds in the headers.

**Horizon has no TWAP or VWAP like ours.** So `scripts/check-prices.mjs` works out both from Horizon's amounts, in whole numbers and without any of the project's Rust code. It gets the same prices and the same journal. The times come from the headers, because Horizon has no milliseconds.

For the 63 ledgers the guest and the JavaScript program also agree: TWAP 0.11456909623505, VWAP 0.11454005782022, digest `2dda784a2aca3acabc12a99a8394d0d3ad3134ae951e3b82f326357b5fdcfa6e`. These 63 ledgers are not in the repository, because their files are too large. They are the whole archive files that `fetch-test-data.sh` cuts the test data from.

The question for mainnet, asked live on 28 December 2026:

```text
https://horizon.stellar.org/trades?base_asset_type=native&counter_asset_type=credit_alphanum4&counter_asset_code=USDC&counter_asset_issuer=GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN&order=asc&limit=6&cursor=284413034988830720-0
```

And for testnet:

```text
https://horizon-testnet.stellar.org/trades?base_asset_type=native&counter_asset_type=credit_alphanum4&counter_asset_code=USDC&counter_asset_issuer=GCZC3VUBR5SJSBTC5LNOBCL6YXEHORPVN3NWYT4MSBTJJ25VYM2X66YU&order=asc&limit=2&cursor=27804145100521472-0
```

The cursor is the place of the first ledger, `ledger × 2^32`. The answers are saved in `test-data/*/horizon-trades.json`. The ledgers come from the Stellar Development Foundation's archives, and [`test-data/README.md`](../test-data/README.md) says from which files.

**What the saved comparison does not show.** All trades in the test data are order-book trades in which XLM was sold. Only the 63 ledgers also have pool trades (3) and trades in which XLM was bought (8), and those are not in the repository. The tests cover both with invented ledgers.

**One known difference in the rules**, which none of these ledgers has: Horizon leaves out an entry only if both amounts are zero, and we leave it out if either is, because it has no price.

## 10. The validators' quorum

**Confirmed: mainnet needs 7 of 10 organisations, and 2 of the 3 validators in each.** The code does not count signatures. It follows both levels, and it was right already, so nothing was changed.

| | Mainnet |
|---|---|
| Organisations | 10, with 3 validators each |
| Needed inside an organisation | 2 of 3 |
| Needed organisations | 7 of 10 |
| Hash | `040355b75766e6799d1ef69ce03f114530a06d922dd64b5e885da907a453841d` |
| Where the list comes from | the foundation's example settings, [stellar/packages at 54046c5](https://github.com/stellar/packages/blob/54046c5c4f9b5804924ed6b3215d452e3909fa16/docs/examples/pubnet-validator-full/stellar-core.cfg) |
| Where the thresholds come from | Stellar Core works them out from that list: a majority inside an organisation, more than two thirds of the organisations |
| Confirmed by | the validators. All 30 signed ledger 66220074, and every vote names this hash. The archive has the quorum set with this hash, and it equals ours |
| In the guest's input | 14 votes: two from each of seven organisations |

The real votes, tried in other combinations (`crates/stellar-archive/tests/quorum.rs`):

| Validators who sign, per organisation | Signatures | Result |
|---|---|---|
| 2 2 2 2 2 2 2 0 0 0 | 14 | enough |
| 2 2 2 2 2 2 1 1 1 1 | 16 | refused: six organisations |
| 3 3 3 3 3 3 0 0 0 0 | 18 | refused: six organisations |
| 3 3 3 3 3 3 1 1 1 1 | 22 | refused: six organisations |
| 1 1 1 1 1 1 1 1 1 1 | 10 | refused |

**A proof means something only to somebody who checks two fields:** `network_id` and `quorum_set_hash`, against values they approved. Anyone can invent validators and have them sign invented prices. Only the hash gives that away, and a test shows it. This is a check of final votes, not of the whole Stellar Consensus Protocol.

## 11. Attacks

63 inputs were given to the guest in the zkVM, and to the same code outside it. Each gave the expected journal, or stopped for the expected reason. 37 of them are real ledgers, most of them tampered with. The others are invented ledgers, signed by invented validators, for what real ledgers do not show.

| # | From the brief | What was tried | Outcome |
|---|---|---|---|
| 1 | Modified transaction data | one byte of the real transaction set | `WrongTransactionSet` |
| 2 | Modified results | one bit of a result; the amount of a real trade | `WrongResults` |
| 3 | Failed transactions | a real failed one turned into a success | `WrongResults` |
| | | invented ones that list trades | left out |
| 4 | Failed operations | one next to a trade, in the same transaction | left out |
| 5 | Duplicate trades | a real trade listed twice; a ledger there twice | `WrongResults`, `BrokenChain` |
| 6 | Wrong pair | the same code from another issuer | `NoTrades` on its own, left out next to a trade that counts |
| | | an asset priced in itself | `SameAsset` |
| 7 | Reversed direction | the real testnet pair turned around | the matching inverse: other volumes, other prices |
| 8 | Zero base amount | entries with no XLM, with no USD, and with neither | `NoTrades` on their own, left out next to a trade that counts |
| 9 | Overflow | the highest possible price for 369 seconds | `Overflow` |
| 10 | Invalid times | the same time twice; backwards; seconds only, in both forms that validators sign; seconds and milliseconds that disagree | `BadCloseTime` |
| 11 | Trades outside the range | the first mainnet ledger left out | its trade no longer counts, and the journal says so |
| 12 | Missing trade data | a real trade left out; a ledger's results left out | `WrongResults` |
| 13 | Unsupported claim atom | `ClaimAtom::V0` | `OldFill` |
| 14 | Fee bump, inner success | a trade whose fee somebody else paid | counted once |
| 15 | Fee bump, inner failure | lists a trade | left out |
| | | says success outside and failure inside | `Malformed` |
| | | says failure outside and success inside (outside the zkVM only) | left out |
| 16 | Malformed XDR | results that end too early | `Malformed` |
| 17 | Truncated input | the last byte missing; an end inside the pair | `Truncated` |
| 18 | Trailing bytes | after the input; after the results | `TrailingBytes`, `Malformed` |
| 19 | Wrong network | one byte of its ID; the other network's name | `UnknownNetwork`, `BadSignature` |
| 20 | Wrong quorum set | one byte; one vote made enough | `OtherQuorumSet` |
| 21 | Wrong journal version | version 1 read as 2, and the other way round | refused by both readers |
| 22 | Wrong scale | another number of decimals | `Decimals` |
| 23 | Wrong rounding | 2/3 | ends in 6, not in 7 |
| 24 | No time | one ledger; trades in the last ledger only | `NoTime` |

Numbers 21 and 22 are about reading a journal, which the guest never does. They are tested on the reader (`crates/price-journal`), and 21 also with journals from both guests.

**Would the tests notice a mistake?** We broke 42 rules in the code on purpose, one at a time. At first one went unnoticed: an entry that costs no USD was counted. It has a test now, and a test fails for each of the 42.

**A second review.** The code was then reviewed once more, separately from writing it. That happened inside the project and is not an outside audit. It found no way to get a wrong price accepted, and no trade missed, doubled or turned around:

- A second reader for Stellar's data found the same 1,608 entries for all 536 pairs in the 63 mainnet ledgers.
- 20,000 random invented price histories gave the same results as exact fractions.
- 16 more rules were broken, chosen separately. Five went unnoticed, and each has a test now that fails without the rule.
- The documents, and not the program, were wrong about how old a price can be. That is corrected.

## 12. Test results

**`./scripts/check.sh` passed in 557 seconds,** in a new clone of commit `428c592` in another folder, with an empty container build cache, in WSL2 on the Windows laptop. 163 tests passed, 0 failed, 0 were skipped:

| Where | Tests | What is new in Milestone 5 |
|---|---|---|
| `crates/sdex-prices` | 39 | all |
| `crates/price-journal` | 8 | all |
| `crates/stellar-archive` | 12 | 3, about whose signatures are enough on mainnet |
| `host/tests/price_guest.rs` | 7 | all: the 63 cases and the image ID, in the zkVM |
| `crates/stellar-auth` | 37 | |
| `crates/ledger-vm-core` | 10 | |
| `crates/proof-artifact` | 15 | |
| `cli` | 3 | |
| `host`, the older guests and Milestone 2's proof | 11 | |
| `contracts/consumer_twap` | 17 | |
| `contracts/groth16-verifier` | 4 | |

The same script also checked, without a complaint:

- the format of all Rust code, and Clippy with warnings as errors. Only the format and Clippy checks leave out `groth16-verifier`, which stays as Nethermind wrote it
- the image ID of all three guests, built from nothing
- the prices of the second program, against the saved answers of Horizon

| Other checks | Result |
|---|---|
| Rules broken on purpose, one at a time | all 47 noticed by a test: 42 before the last tests were added, the other 5 after. The rules themselves did not change in between |
| Each of the seven commits on its own | builds without a warning, is formatted, and passes the tests of the crates it changes: 20 tests after the first, 59 after the last |
| `cargo test -p sdex-prices` on Windows, without Linux | 39 passed |

One run before this one failed: Clippy refused a needless `&` in a new test. It is fixed, and the numbers above are from the full run after that.

## 13. What it costs

Measured on the Windows laptop, in WSL2 (Ubuntu 24.04, AMD Ryzen 7 5800H, 16 threads, 7.5 GiB for WSL2), with `RISC0_INFO=1`. Only run, not proved.

| | Mainnet | Testnet |
|---|---|---|
| Ledgers | 4 | 4 |
| Input | 322,072 bytes | 32,504 bytes |
| Signatures checked | 14 | 2 |
| Trades | 5 | 1 |
| Cycles of the program itself | 19,792,098 | 2,362,090 |
| All cycles, with RISC Zero's own | 23,068,672 | 3,145,728 |
| Segments | 22 | 3 |
| Time of the run | 3.4 to 4.9 seconds in four runs | 0.5 to 1.2 seconds in four runs |
| Peak memory of RISC Zero's executor | 55 MiB | 19 MiB |

**These say nothing reliable about how long a proof takes.** That has not been measured.

## 14. Comparison with Milestone 4

The same ledgers and signatures, in cycles of the program itself, which is the number Milestone 4 reported:

| | Milestone 4 | Milestone 5 | Difference |
|---|---|---|---|
| Mainnet | 14,450,909 | 19,792,098 | +5,341,189, or 37% |
| Testnet | 2,059,005 | 2,362,090 | +303,085, or 15% |

Milestone 4 only hashes the results. Milestone 5 also has to decode them, all of them, to find the few trades that matter: 658 transactions in the four mainnet ledgers.

This changes what a longer range costs. For Milestone 4 one more mainnet ledger was cheap (about 180,000 cycles), and the signatures were 92% of the work. Now it is about 1.7 million, nearly as much as two signatures:

| Mainnet | 4 ledgers | 63 ledgers |
|---|---|---|
| Input | 322,072 bytes | 3,704,228 bytes |
| Signatures checked | 14 | 14 |
| Trades of the pair | 5 | 206 |
| Cycles of the program itself | 19,792,098 | 122,287,243 |
| Segments | 22 | 143 |
| Time of the run | 3.4 to 4.9 seconds | 22 seconds |
| Peak memory of RISC Zero's executor | 55 MiB | 87 MiB |

The new guest is compiled with two settings that the older ones do not have (`lto = "fat"` and `codegen-units = 1`). Without them it took 22,983,757 cycles on mainnet and 2,684,654 on testnet.

## 15. Can the contract on testnet use this journal?

**No, and it was not changed.** `contracts/consumer_twap` still builds to the deployed WASM, SHA-256 `4f962fcb71cb6b499ca646e1111212e69a75ce0771835d9a8465750f9ab0906d`, on the laptop that deployed it. In Linux on the same laptop it gives `469026df142d1392504c6f78d8d00b561ac49271715e3b3ecca9f30a171ef11a`. The cause is known from [Milestone 3](milestone-3-security-checks.md#is-the-lockfile-reproducible): `cargo build` writes the path of its folder into the file. To compare, build the whole `contracts` workspace. Building one contract alone (`-p consumer-twap`) gives a third file. The only difference we found there is a feature of `syn`, a tool that runs while compiling; the contract's own libraries are the same.

- The deployed contract, `CCMTRIA73AX2V7GOZSKCAJF62FQZOBOFMSXDSV6E5UF23IDKBDKCXM5I`, accepts only the image ID of the tiny guest from Milestone 1, and that can never be changed.
- A new copy of it, created with the new image ID, could record these journals: it takes any bytes that a proof covers. **That would be unsafe.** It does not read the journal, so it would record a price from invented validators, of the wrong asset, or from last year.

Milestone 6 needs a new contract. `crates/price-journal` is made for that: it needs no standard library and has no dependencies.

## 16. Limitations and security risks

**Risks in the price itself.** A proof would show that the calculation is right, not that the price is fair.

- **One tiny trade can set the TWAP.** Every trade counts, also the smallest. In a path payment, stellar-core lets the payer give an offer far more than it asked for. So somebody can pay 0.0000001 USDC for 0.0000001 XLM, a price of 1 instead of 0.11, for next to nothing. In a ledger without other trades, that is the price until the next trade. The VWAP hardly moves. A test shows it with invented ledgers: a TWAP of 0.625 next to a VWAP of 0.25. We read this in stellar-core's code (`OfferExchange.cpp`) and did not try it on a network.
- **The journal does not say when the last trade happened.** It says when the first and the last ledger of the average closed. If nobody traded in between, the price is as old as the start, however recent the end is. In our testnet example the only trade is 15 seconds older than the end.
- **A large volume does not protect the TWAP.** Trades in the last ledger add to the volume and have no part in the TWAP.
- **A price can be 0**, if it is below 0.00000000000001. A contract must not divide by it.
- **Trading with oneself** cannot be told from real trading.
- **Whoever makes the proof picks the ledgers**, and can look for a range that suits them.

A contract that uses these prices should require a recent start, a minimum length of time, a minimum volume, a TWAP close to the VWAP, and prices above 0. [prices.md](../docs/prices.md#what-a-contract-has-to-check) has the whole list.

**Limits of what was built.**

- No proof of this guest exists, and no contract accepts its journals.
- Only trades of Stellar's own exchange. Exchanges that run as contracts are not included, so this is not the price on all of Stellar.
- Only protocol 30, only ledgers with closing times in milliseconds, and only ranges whose next ledger has transactions.
- A range needs one ledger after its first trade, or there is no TWAP.
- At the highest price Stellar can have, the TWAP overflows after 369 seconds and the guest refuses. Real prices are far below that.
- One machine built and ran it. No Mac has.

**Assumptions, not checked by the guest:**

- The validators behind the approved `quorum_set_hash` are honest, and their keys have not leaked.
- They ran the transactions correctly. The guest checks that they signed the results, not that the results are right.
- RISC Zero 3.2.0 and its versions of `sha2`, `crypto-bigint` and `curve25519-dalek` are correct. They are pinned by commit, and we have not audited them.

Nobody outside the project has audited any of this.

## 17. Reproduction

On any computer with [rustup](https://rustup.rs), without Docker. The rules, and real ledgers outside the zkVM:

```bash
cargo test --locked -p price-journal -p sdex-prices -p stellar-archive
```

On any computer with [Node.js](https://nodejs.org) 18 or later. The second calculation, compared with live Horizon (`--saved` compares with the saved answer instead):

```bash
node scripts/check-prices.mjs
```

Where the ledgers come from (downloads 7 MB and compares):

```bash
./scripts/fetch-test-data.sh
```

On Ubuntu 24.04, x86_64 or WSL2, with about 20 GB of free disk. The guest on real ledgers, with trades, journal, digest and cycles:

```bash
./scripts/setup-linux.sh
./scripts/run-prices.sh
```

Every attack inside the guest, and the image ID:

```bash
cargo test --locked -p ledger-vm-host --test price_guest -- --nocapture
```

All of it, with Milestones 1 to 4 and the contracts. The last check needs Node.js, and the script says so if it skips it:

```bash
./scripts/check.sh
```

None of these writes to `proofs/` or to a recorded image ID.

## 18. What Milestone 6 needs

The roadmap has changed: the proof is Milestone 6, and the new contract is Milestone 7.

1. **Decided: the contract protects against the tiny trade and the old price, not the guest.** It limits how far the TWAP and the VWAP may be apart, and how old the start is. Both are safe with this journal, so the guest is final and can be proved.
2. **A real Groth16 proof of this guest.** That needs a machine that can make one. This run has 22 segments to prove and join, and the one in Milestone 2 had a single one, so its time says little about this. It has to be measured. The testnet ledgers have only 3 segments and are the easier first step.
3. **Keep the proof from before the last step too** (the STARK receipt), so that the last step can be repeated without proving everything again.
4. **Check the proof with a program that cannot make one**, on another machine than the one that made it.
5. **A second machine** that builds the guest and gets the same image ID.
6. For Milestone 7: **a new contract** that reads journal version 2 and makes every check in prices.md. The old contract stays as it is. Putting the new one on testnet needs approval first.

## 19. Every requirement

| Part of the brief | State | Where |
|---|---|---|
| 1. Older proofs, contracts, IDs and reports preserved | PASS | `git diff f805a8e` is empty for `proofs`, `contracts`, the older guests and their libraries. Sections 3 and 15 |
| 2. Only checked data | PASS | The guest checks the ledgers before it reads a trade, and reads the same bytes. Section 5 |
| 3. Trades taken out | PASS | Section 5. `ClaimAtom::V0` is refused, because it ended with protocol 18 |
| 4. TWAP and VWAP defined, whole numbers only | PASS | Sections 6 and 7 |
| 5. Journal version 2 | PASS | Section 4. Left out on purpose: the rounding rule and a name for the calculation, with the reasons in [prices.md](../docs/prices.md#the-journal-version-2) |
| 6. Validators' quorum | PASS | Section 10 |
| 7. Horizon | PASS | Section 9 |
| 8. All 24 attacks | PASS | Section 11. Numbers 21 and 22 are tested on the reader, since the guest never reads a journal |
| 9. Cycles, time and memory | PASS | Section 13 |
| 10. The old contract looked at, not changed | PASS | Section 15 |
| 11. Reproducible | PASS | Sections 12 and 17, on one computer. A second one has not tried |
| 12. This report | PASS | |

## 20. For the four scores

Only what can be checked in the repository:

- **Working product.** `./scripts/run-prices.sh` runs the guest on real mainnet ledgers and prints the trades and both prices. `node scripts/check-prices.mjs` gets the same prices without any of that code.
- **Innovation.** Most price oracles ask you to trust whoever reports the price. Here the price comes out of ledgers that the validators signed, and a program anyone can rebuild worked it out. We have not searched for every similar project, and claim no first.
- **Market fit.** Meant for contracts that need a price of a Stellar asset, such as lending or settlement. No one uses it yet, and no contract accepts it before Milestone 7.
- **Code quality.** Two small libraries with tests, checked arithmetic, one error for each reason, and a full check in one script.

## 21. Files

- **New:** `crates/price-journal`, `crates/sdex-prices`, `methods/price-guest`, `host/examples/prices.rs`, `host/tests/price_guest.rs`, `crates/stellar-archive/tests/quorum.rs`, `scripts/check-prices.mjs`, `scripts/run-prices.sh`, `docs/prices.md`, and `prices.json` and `horizon-trades.json` for both networks in `test-data`.
- **Changed:** `Cargo.toml`, `Cargo.lock`, `host/Cargo.toml`, `host/src/lib.rs`, `methods/Cargo.toml`, `methods/build.rs`, `scripts/check.sh`, `README.md`, `docs/guest-build.md`, `docs/trust-model.md`, `test-data/README.md`.
- **Deleted:** none.
