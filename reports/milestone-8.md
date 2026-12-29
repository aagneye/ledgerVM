# Milestone 8: the whole way, in one run

29 December 2026. Goal from the brief: join every part, from Stellar's public archive to a price that a contract gives out, with real data and nothing made up in between.

## 1. Verdict: PASS

## 2. The run

On 29 December 2026, on the laptop, with commit `6f2c8de`. Nobody chose these ledgers: they were the newest the archive had.

| Step | What came out | Time |
|---|---|---|
| 1. Fetch | testnet ledgers 6497651 to 6497662, about one minute of Stellar | 46 s |
| 2. Input for the guest | 134,224 bytes. The guest accepts it, in 4,598,076 cycles | 10 s for the file |
| 2. STARK proof | `stark.json` | 40 min 14 s |
| 2. Groth16 proof | `proof.json` | 2 min 12 s |
| 3. Check | `VALID`, in Linux and again on Windows | under 1 s |
| 4. Contract | created on a Stellar network of our own. It refused five changed copies and accepted the real one | 22 s |

The price that the contract gives out:

| | |
|---|---|
| Pair | XLM in Circle's test USDC |
| Trades | 10, together 7,646.1770071 XLM for 11,972.6450439 USDC |
| Average over time | 1.56592268940953 |
| Average by volume | 1.56583414597681 |
| Digest of the journal | `1ce608b6b9d36e1ed2c477c4b0d1771cbc3bac7e27b740125718b3754075cd6e` |

On testnet anybody gets free money, so this price says nothing about XLM.

[`check-prices.mjs`](../scripts/check-prices.mjs), which shares no code with the guest, read the same ten trades from the archive files, found the same ten at Stellar's Horizon server, and worked out the same two averages and the same digest.

The proof and its STARK are in [`proofs/milestone-8`](../proofs/milestone-8/testnet-6497651-6497662), its ledgers in [`test-data`](../test-data).

**It was too old for real use.** The contract's limits in this run accept anything from the last ten years. The oldest price in this proof was already 54 minutes old when the proof was ready, partly because of the interruptions in section 5. With the limits we suggest, the contract answered `TooOld` to an earlier proof of ours, as it should.

**On testnet.** The same script ran on Stellar's public testnet on the same day, with the owner's permission and the proof of Milestone 6. [price-consumer.md](../docs/price-consumer.md#one-on-testnet) names the contract and the transaction. Later that day `demo.sh` put this proof there too, in transaction [`950797e5…`](https://stellar.expert/explorer/testnet/tx/950797e5241f3e5be4d0e3d5d3abab9a27f02e4e19d763811b32c505aeff4b5d), with every answer as expected.

## 3. What was built

- **`scripts/fetch-ledgers.sh`** downloads any range of ledgers, or the newest ones, and keeps only the parts the guest needs. Nothing in them is trusted.
- **`ledgervm settings`** prints whom and what a price contract should trust: the program, the network, the validators and the two assets. They come from this repository and never from a proof. A contract set up from a forged proof would accept that proof.
- **`scripts/price-on-stellar.sh`** creates the verifier and the price contract, offers the contract five changed copies of the proof, then the real one, then the real one again, and reads the price back. It stops at the first answer that is not the expected one.
- **`docs/end-to-end.md`** has the four commands, what to do when one fails, and every setting.
- **Two repairs in the prover.** Bad ledgers leave no file behind that would stand in the way of good ones. A result is never replaced, not even by a second run that finishes later.

## 4. The ten requirements

| # | Requirement | Evidence | Status |
|---|---|---|---|
| 1 | A workflow others can repeat | The commands of section 2 are those of [end-to-end.md](../docs/end-to-end.md), run as written there | PASS |
| 2 | Real, authenticated input | The newest testnet ledgers at the time of the run. The guest checked their signatures, chain and results | PASS |
| 3 | The complete data path | One run from the archive to the price, in section 2 | PASS |
| 4 | The consumer gets the right journal | The script compares the digest that the contract stored with the one in the proof file, and stops if they differ | PASS |
| 5 | The proof belongs to exactly this journal | The same seal with a price that is 0.00000000000001 higher: `InvalidProof` from the real verifier | PASS |
| 6 | Stored and read correctly | `fresh_price` gives back the ledgers, times, volumes, count and both averages of the proof | PASS |
| 7 | Bad input and failed proofs | One changed byte in the ledgers: refused before proving. Five changed copies of the proof: refused by the contract | PASS |
| 8 | Duplicate requests | The same proof again: `AlreadyAccepted`. The same proving command again: `a proof is never overwritten` | PASS |
| 9 | Interrupted execution and recovery | Section 5 | PASS |
| 10 | All settings and environment variables | One table in [end-to-end.md](../docs/end-to-end.md#all-settings) | PASS |

## 5. Interrupted on purpose

| What we did | What happened |
|---|---|
| Killed everything after 150 seconds of proving | Only the guest's input was left, and no half-written file |
| The same command again | It started the STARK proof from the beginning |
| Killed everything the moment `stark.json` was there | `stark.json` was complete |
| Asked for another pair in the same folder | `asks for something else: use another folder` |
| The same command again | `going on from /root/run/stark.json`, and the proof was ready 3 minutes later |
| The same command once more | `a proof is never overwritten` |

False ledgers, offered to the same prover:

| Changed | Answer, before any proving |
|---|---|
| One byte of a result, so that it cannot be read | `xdr value invalid` |
| One trade, 0.0000001 XLM larger | `WrongResults(6497655)` |
| The parent's hash in the first header | `BrokenChain(6497652)` |
| A validator's signature | `BadSignature` |
| The signature of who proposed the ledger | `DifferentValues` |

Two changes were not refused, because the prover never uses what was changed: the hash written next to a header (the guest works it out itself), and the signature of a message that is not needed. In both cases the guest's input was the same as before, byte for byte.

## 6. What a review found

A second review read the new scripts, the prover's commands and the guides. It is an internal one. It found no way to get a wrong proof or price accepted. What it did find is repaired:

| Found | Repaired |
|---|---|
| An old variable (`SOROBAN_RPC_URL`) or a `.env` file could send the contracts to another network than the command named | The scripts now set the address themselves. Tried with both: before, the CLI went to the wrong address, now it does not. `testnet-demo.sh` had the same fault |
| When the Stellar CLI failed, the script ended without a word | It prints what the CLI reported |
| `VERIFIER` let the caller name any verifier, and the guide said no setting matters for trust | The setting is gone. The script always creates its own |
| After refused ledgers, the file from that attempt blocked the next one | No file is written before the guest accepts the ledgers |
| The script went on with a file that holds no Groth16 proof of prices, and one refusal then looked right for the wrong reason | It stops at once |
| Two runs that end in the same place: the later one replaced the proof of the first | Refused, and the later result is kept next to it |
| Three smaller ones: Rust not found right after the setup, `realpath` missing on older Macs, Docker missing from a list | Corrected |

## 7. Commits

| Commit | What |
|---|---|
| `811c224` | `ledgervm settings`, with tests |
| `b022cc1` | `scripts/fetch-ledgers.sh` |
| `9db373b` | `scripts/price-on-stellar.sh` |
| `b0b2526` | `docs/end-to-end.md` |
| `cfe30aa` | `testnet-demo.sh` goes to testnet whatever the environment says |
| `4906cd5` | the two repairs in the prover, with tests |
| `6f2c8de` | `scripts/demo.sh`: the contract part in one command, with the proof of Milestone 6 |
| `fca7b8f` | the demo shows the price in plain form and says when it is building |
| `e1ae57b` | a pair in the guide that is traded every minute |
| `bfd6cae` | the price contract on testnet, and what it costs |
| `9ec4cfc` | the demo also shows a quiet market being refused |
| `5f2aa7f` | the proof of this run with its ledgers, and tests for it |
| `4a95836` | the demo uses this proof |

## 8. Tests

| What ran | Result |
|---|---|
| `scripts/check.sh` in Linux, on `6f2c8de`, the commit of this run | 230 passed, 0 failed, 0 skipped |
| `host/tests/price_proof.rs`, now with the proofs of Milestones 6 and 8 | 3 passed, 0 failed |
| `scripts/fetch-test-data.sh`: every test ledger fetched again and compared | 24 checksums right, 0 wrong |
| `node scripts/check-prices.mjs`, asking Horizon | the same trades, averages and digests for all three sets of ledgers |
| `scripts/demo.sh local` with the new proof | every answer as expected, in 22 seconds |

Milestone 11 runs all of it once more, on the last commit with code.

## 9. Limitations

- **The run of section 2 ended on a Stellar network on our own computer.** It is the same software as Stellar's, in the official container. The proof went to public testnet afterwards, in a run of its own.
- **The limits in the demo are far too loose for real use:** see section 2.
- **Nothing runs by itself.** Somebody has to start the four commands. There is no service that keeps a price fresh.
- An interrupted STARK proof starts from the beginning. RISC Zero keeps nothing in between.
- No Mac has run this.

## 10. For the four scores

Only what can be checked in the repository:

- **Working product.** Four commands from Stellar's archive to a price in a contract, and each says what it did.
- **Innovation.** Every step can be done by somebody you do not trust: the archive, the prover and the sender. The contract finds out.
- **Market fit.** A lending contract can read the result through SEP-40, Stellar's standard for prices. The time a proof takes is what limits it today.
- **Code quality.** Each step refuses bad input with a reason, and the guide says what to do about it.

## 11. What Milestone 9 needs

1. The reviews' findings, all of them, with tests or a reason.
2. Random and hostile input for every part that reads data.
3. A page that says who could attack this, and what stops them.
