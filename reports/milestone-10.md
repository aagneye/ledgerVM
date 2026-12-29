# Milestone 10: speed, limits and running it again and again

29 December 2026. Goal: measure what is there, push it until it breaks, and make something faster only where a number shows that it is slow.

## 1. Verdict: PASS

Everything planned was measured or tried. The graphics cards came last, on a rented server.

## 2. The machine

The Windows laptop of Milestone 6: AMD Ryzen 7 5800H, 16 threads, WSL2 with 7,642 MiB of memory, and no graphics card used unless it says so. Every number below was measured on it, except those of the [server with graphics cards](#with-graphics-cards). Other programs ran at the same time, a large download among them, so an idle laptop would be a little faster. The cycles do not depend on the machine.

## 3. Longer ranges of ledgers

Real mainnet ledgers that all end at ledger 66220094, XLM in Circle's USDC. This is the guest without a proof:

| Ledgers | Input, bytes | Signatures | Trades | Cycles of the program | Cycles with padding | Pieces | Whole run | Memory of RISC Zero's executor |
|---|---|---|---|---|---|---|---|---|
| 1 | 415,940 | 14 | 0 | refused, `NoTrades` |  |  | 1.6 s | 52 MiB |
| 2 | 470,668 | 14 | 0 | refused, `NoTrades` |  |  | 1.7 s | 52 MiB |
| 4 | 577,376 | 14 | 2 | 21,773,978 | 26,214,400 | 25 | 1.8 s | 57 MiB |
| 8 | 758,744 | 14 | 3 | 27,545,170 | 32,768,000 | 32 | 2.3 s | 58 MiB |
| 16 | 1,116,076 | 14 | 7 | 40,191,485 | 49,807,360 | 48 | 3.4 s | 62 MiB |
| 32 | 1,957,320 | 14 | 23 | 65,447,789 | 78,643,200 | 75 | 5.6 s | 62 MiB |
| 63 | 3,704,228 | 14 | 206 | 122,287,243 | 149,946,368 | 143 | 7.8 s | 85 MiB |

- The signatures cost the same for every range, because only the last ledger's are checked. The hash chain covers the others.
- From 4 to 63 ledgers the cycles grow 5.6 times, and the trades 103 times. What costs is the size of the ledgers, not the trades of this pair.
- We stopped at 63, 5 minutes and 10 seconds of mainnet. The archive keeps 64 ledgers in one file, and the guest needs the one after the last. It has no limit of its own: the server later proved 200 ledgers, [below](#with-graphics-cards).
- **A pair nobody trades:** USDC in a token of testnet, over the same 63 ledgers. Refused with `NoTrades` after 7.1 s.

## 4. The same run 20 times

Four testnet ledgers. All 20 runs gave the same journal (`083ba95d04af9a08…`), 2,362,090 cycles and 3,145,728 with padding. The guest took 0.23 to 0.27 s.

## 5. Making a proof

Both real proofs, made on this laptop's processor, with `LEDGERVM_SEGMENT_PO2=19`:

| | Milestone 6 | Milestone 8 |
|---|---|---|
| Testnet ledgers | 4 | 12 |
| Trades | 1 | 10 |
| Cycles of the program | 2,362,090 | 4,598,076 |
| Cycles with padding | 3,145,728 | 6,291,456 |
| STARK proof | 1,274 s | 2,414 s |
| Groth16 proof | 157 s | 132 s |
| Together | 24 min | 42 min |
| Most memory, STARK | 5,563 MiB | 5,525 MiB |
| Most memory, Groth16 | 7,619 MiB | 7,611 MiB |

- Twice the cycles took 1.9 times as long, at about the same memory. The pieces are proved one after another, so a longer range needs more time and not more memory.
- The Groth16 step costs the same for every range.
- During part of the second STARK proof, tests ran on the same laptop.

### On the laptop's own graphics card

29 December 2026. The laptop has an NVIDIA GeForce GTX 1650, a small card with 4 GB. The same program, the same twelve ledgers and the same pair as in Milestone 8's proof, with `LEDGERVM_SEGMENT_PO2=18`:

| 12 testnet ledgers | On the processor | With the card |
|---|---|---|
| STARK proof | 2,414 s | **124 s**, on the card |
| Groth16 proof | 132 s | 134 s, on the processor |
| Together | 42 min | **4 min 18 s** |
| Most memory of the card | | 2,663 MiB |
| Most memory of the computer, STARK | 5,525 MiB | 1,187 MiB |
| Most memory of the computer, Groth16 | 7,611 MiB | 7,615 MiB |

- **Both files are [in this repository](../proofs/milestone-10/laptop-testnet-6497651-6497662).** `ledgervm` says `VALID` to both, and all 292 bytes they publish are the ones of Milestone 8. Our verifier on testnet accepts the new proof in a trial run, and refuses it with one digit changed.
- **Mainnet:** the STARK proof of ledgers 66220070 to 66220073 took 7 min 53 s, with 2,663 MiB on the card. By that number, a quarter of an hour of mainnet would take this card about 2 hours.
- **No code changed.** The pieces are smaller, so that they fit into 4 GB. Pieces of the default size needed 10,175 MiB on the server.
- **The first build of the GPU code took 75 minutes** on this laptop. Later builds take seconds.
- These are the times of the two proofs, as in the other tables. Both commands together, with compiling our own code and checking the results, took 5 min 35 s.
- The Groth16 step ran on the processor, because RISC Zero's part for graphics cards was not installed. Whether that part fits into 4 GB was not tried. [How to do the same](../docs/proving.md#a-small-card)

### With graphics cards

29 December 2026, on the [server of Milestone 6](milestone-6.md#on-the-azure-server), with the same program and the default `LEDGERVM_SEGMENT_PO2=20`. Each line is one real proof on **one** Tesla T4, a card from 2018 with 16 GB:

| Ledgers | Trades | Pieces | Cycles with padding | STARK | Groth16 | Both | The laptop's processor, for the same |
|---|---|---|---|---|---|---|---|
| 4 of testnet | 1 | 3 | 3,145,728 | 15 s | 8 s | **23 s** | 24 min |
| 12 of testnet | 10 | 6 | 5,767,168 | 27 s | 8 s | **35 s** | 42 min |
| 120 of testnet | 40 | 18 | 18,350,080 | 87 s | 8 s | **1 min 35 s** | |
| 4 of mainnet | 5 | 22 | 23,068,672 | 111 s | 8 s | **1 min 59 s** | |
| 15 of mainnet | 100 | 47 | 49,283,072 | 235 s | 8 s | **4 min 3 s** | |
| 48 of mainnet | 44 | 110 | 115,343,360 | 556 s | 8 s | **9 min 24 s** | |
| 63 of mainnet | 206 | 143 | 149,946,368 | 728 s | 8 s | **12 min 16 s** | |
| 200 of mainnet | 69 | 383 | 400,818,176 | 1,911 s | 8 s | **32 minutes** | |

- **Memory:** at most 10,175 MiB on the card and 11,138 MiB in the computer, with up to four proofs at once. The card's share is about the same for every range.
- **These are our first proofs of mainnet prices.** The 63 ledgers are the ones in section 3: 5 minutes and 10 seconds, TWAP 0.11456909623505 and VWAP 0.11454005782022 USDC for one XLM.
- **About 60 to 70 times faster than the laptop's processor** for the same ledgers, and 7 times faster than the laptop with its card.
- **One card is still slower than mainnet.** It needed 12 minutes for the 5 minutes above, and 32 for the 200 ledgers, which are 16 and a half minutes.
- **More cards share the work.** Three cards proved three neighbouring ranges of 15 ledgers at the same time. All 45 were done after 4 min 31 s, with the reading and checking, and mainnet needed about 3 min 45 s to make them. The cards did not slow each other down: every run did 200,000 to 215,000 cycles a second, however many there were at once. Each range gives a price of its own.
- **A price can be fresh enough.** The 200 mainnet ledgers were nearly the newest there were. When their proof was ready, the average had begun 52 min 41 s ago and ended 37 min 16 s ago. For the newest 120 ledgers of testnet, download and proof together took 118 seconds.
- The whole command takes 10 to 45 seconds more than both steps: it reads the ledgers, tries them without a proof and checks the results.

**Checked twice.** `ledgervm` on the laptop, which cannot make proofs, says `VALID` to all 26 files. For each range that is not in this repository, the second price program of Milestone 5 worked out the averages from Horizon's trades. All 292 bytes were the same as in the proof. For that we pointed it to other folders, let it read more than 200 trades, and had it leave out trades with nothing on one side. Horizon lists one of those in the 48 ledgers, 0.0000001 XLM for 0 USDC. It is the one difference in the rules that [Milestone 5](milestone-5.md) names, met here for the first time.

**Check one yourself.** The proof of the 200 mainnet ledgers is in [proofs/milestone-10](../proofs/milestone-10/README.md), with the command that checks it. The files of the others are not in this repository, and nothing here depends on them. These are the SHA-256 of all of them:

| Range | `proof.json` |
|---|---|
| testnet 6473657 to 6473660 | `a135c45b7683ed84c2be12894946d5a8197d2cfbb9e32194e0024f99a4bc7b54` |
| testnet 6497651 to 6497662 | `24ae89bbfca6c09af7c31ab37d4bbf3f494c6368d3f1282a10e25c1c6188be6c` |
| testnet 6499911 to 6500030 | `78246d42b666674514979cc145677ae3e232ddfc9ca09d61852941aedd4ed5e7` |
| mainnet 66220070 to 66220073 | `48acd4f56d1a205381a2472c62ed428da7f312d4b3b22ed9c8d3d1f599121719` |
| mainnet 66220032 to 66220046 | `d002863147c318514e96396f8d76eb48b9acb6d58fc5de0e86acd0a9d7b0e880` |
| mainnet 66220047 to 66220061 | `15fb312d22cb45daabad3e4b9a1cc56f147a8321be2f4a251de7dbcdd28d03f8` |
| mainnet 66220062 to 66220076 | `be6a1ba88dba5c2ecfedaf8897cd67a75d086b459e2a51f36680f0b21636285e` |
| mainnet 66246415 to 66246462 | `24ba990983f504c05c19568ccadf03ff752303f065dd33a1cbf5c8f1b9be9843` |
| mainnet 66220032 to 66220094 | `3985e04a2c4d29ef3c30df9b6acef12f9a51ca3eca53b413fbcc68f31848a1d5` |
| mainnet 66246071 to 66246270 | `2c3a1756d3c57cf82eabe2568831a996e11841671d09e869dea50dae87954bc2` |

**A contract with the limits we suggest took the price of the 200 ledgers.** That was a contract on a network of our own, on the same server, created by `scripts/price-on-stellar.sh` with a `max_age_ms` of 1 hour, a `min_duration_ms` of 15 minutes and a `max_deviation_bps` of 1%. The average covers 15 min 25 s.

- With the `min_base_volume` we suggest, 5,000 XLM, the answer is `VolumeTooSmall`, because only 1,263 XLM had been traded. The script stopped there, at its first changed copy: the contract looks at the volume before the proof. The real proof got the same answer from a contract that asks for ten times what was traded.
- With 100 XLM the real proof was accepted, 53 minutes after the average had begun. Before that the contract refused five changed copies, and afterwards the same proof a second time.
- That left 7 minutes until `fresh_price()` answers `TooOld`. For a price that is always there, several cards have to take turns, or the card has to be faster, or `max_age_ms` larger.

**What did not give a proof:**

- The 12 newest ledgers of mainnet, and the 12 newest of testnet: `NoTrades`. Nobody had traded the pair in those ledgers. The guest refused both before any proving.
- Three ranges cut out of the download of a longer one. The prover stopped and named the ledger it had no transactions for. Each range needs a download of its own, because the signatures come from the ledger after its last.
- The first try at the 15 minutes, with 180 ledgers. We stopped it ourselves: an average begins with the first trade, so it would have been a little too short.

**What it cost:** the server ran for 58 minutes, at 4.352 US dollars an hour. That is about 4.20 dollars for all of this, the building and the tests included. Afterwards our files were deleted and it was switched off.

## 6. Checking a proof

`ledgervm verify`, the optimised build, five times each:

| File | Size | Time | Memory |
|---|---|---|---|
| `proof.json`, Groth16 | 2,130 bytes | 0.02 s or less | 4 MB |
| `stark.json`, STARK | 448,217 bytes | 0.03 to 0.04 s | 5 MB |

## 7. What the contract uses

From the transaction on Stellar's testnet that recorded the price of Milestone 6's proof, [`f50eb6a0…`](https://stellar.expert/explorer/testnet/tx/f50eb6a00fd8e8f25e038881d2924a076b55f4c4b2b4a54980248ed31c47645b). The limits were read from testnet and mainnet on the same day, and are the same on both:

| `submit`, with the real proof | Used | Allowed in one transaction |
|---|---|---|
| Instructions | 36,414,093 | 400,000,000 |
| Memory | 2,819,300 bytes | 41,943,040 bytes |
| Bytes written | 536 | 132,096 |
| Bytes of events | 592 | 16,384 |

| What it cost on testnet | XLM |
|---|---|
| The first price, in total | 8.8274 |
| of which rent, to keep the contract and its price for the next 30 days | 8.8257 |
| of which all the rest, the check of the proof included | 0.0017 |
| Creating the two contracts, in four transactions | 3.8592 |
| The first price in a second contract with the same code, 79 minutes later, in total | 0.0975 |
| of which rent | 0.0958 |

- **Nearly all of that rent is for the contract's code.** Contracts with the same code share it. When the second one took [its price](https://stellar.expert/explorer/testnet/tx/950797e5241f3e5be4d0e3d5d3abab9a27f02e4e19d763811b32c505aeff4b5d), the code was already paid for, except for the 946 ledgers since the first.
- **Rent is what costs, not the proof.** Each accepted price extends the 30 days again. By Stellar's rules that pays only for the time since the last one, so the rent is about the same per month however many prices come in. We have not measured a second price in the same contract.
- **A network of your own shows far too little.** There the same transaction cost 0.0461 XLM, because rent grows with everything a network stores, and that one was nearly empty.
- **Mainnet was not measured.** Its settings for rent are the same as testnet's, with one difference: a new contract there has to be paid for 120 days at once.

## 8. Trying to exhaust it

Files offered to the prover in place of ledgers:

| Input | Answer | Time | Memory of the executor |
|---|---|---|---|
| Empty | `Truncated` | 0.1 s | 13 MiB |
| One byte missing | `Evidence(Truncated)` | 0.1 s | 13 MiB |
| One byte too many | `Evidence(TrailingBytes)` | 0.1 s | 13 MiB |
| 1 MB of random bytes | `NotAnAsset` | 0.4 s | 22 MiB |
| A good one and 10 MB of zeros | `Evidence(TrailingBytes)` | 9.6 s | 108 MiB |
| A good one and 100 MB of zeros | `Evidence(TrailingBytes)` | 71 s | 407 MiB |
| A good one and 1 GB of zeros | none: we stopped it after 300 s | | 1,507 MiB, and 3.2 GB in the prover itself |

None of them left a proof or an unfinished file behind. A real input for 63 mainnet ledgers has 3.7 MB. The prover has no upper limit for its input: whoever gives it a 1 GB file only slows down their own computer, and nobody can send it one from outside.

**A full disk.** The input was written to a disk with 16 KB of space. The program stopped with `No space left on device`. No file had the name of a finished one, so the next attempt can start. What stays is a part, and its name ends in `.unfinished`.

## 9. What was made faster

**Nothing in the code, so there is no before and after.** The numbers show one bottleneck, the proof itself, and it cannot be made faster from outside the guest:

- The guest's code is fixed by its image ID, and a real proof of it exists. Any change would make that proof belong to an old program. Milestone 5 had already compared two ways to compile it, and kept the faster one.
- It already uses RISC Zero's circuits for SHA-256 and for the arithmetic of signatures.
- The other parts take seconds, or less: download, dry run, checking, and the contract.

What helps is a graphics card, without any change to the code: [section 5](#on-the-laptops-own-graphics-card). For a next version: spreading the pieces of one range over several cards.

## 10. Commits

None on code. The measurements ran on `6f2c8de`. After it came scripts, documents, and the proof of Milestone 8 with its test.

## 11. Tests

No code changed, so there is nothing new to test. The full check of `6f2c8de`, the commit that was measured: 230 passed, 0 failed, 0 skipped. Milestone 11 runs it again on the last commit.

| Planned | Where | Status |
|---|---|---|
| Cycles, input size, signatures, trades, longer ranges, run time of the host | section 3 | PASS |
| Time to make a proof, and memory of the processor | section 5 | PASS |
| Time and memory of a graphics card | section 5 | PASS |
| Time to check a proof | section 6 | PASS |
| What the contract uses | section 7 | PASS |
| Small and large ranges, many trades, ranges without a trade | section 3 | PASS |
| Large inputs, bad data, exhausting it, a full disk | section 8 | PASS |
| The same run again and again | section 4 | PASS |
| Faster only where a number shows a need, with before and after | section 9 | PASS, nothing changed |

## 12. Limitations

- **It is slow without a graphics card.** In an hour this laptop's processor could prove about a minute and a half of testnet. Four mainnet ledgers, 20 seconds, would take it about three hours. Both are estimates from the two proofs above and the cycles in section 3. The laptop's small card needed 8 minutes for those four.
- **One card does not keep up with mainnet.** By the numbers in section 5 it takes two or three. We have not run it all day.
- One laptop with one small card, and one server with one kind of card. No Mac was measured.
- The mainnet ledgers are five minutes of one evening, 27 December. Busier ledgers cost more.
- A full disk at the end of a STARK proof would lose that proof. Only the writing of a file was tried on a full disk, not a whole proof.

## 13. Against the hackathon's four criteria

- **Working product.** It was run on up to 63 mainnet ledgers and on bad files of up to 1 GB, and it says what is wrong.
- **Innovation.** The cost of proving Stellar's own signatures and trades is now known, with real ledgers.
- **Market fit.** On Stellar it fits easily: 9% of what a transaction may use, and about 9 XLM of rent a month on testnet, which all contracts with this code share. A card from 2018 proves a quarter of an hour of mainnet in about half an hour. What is missing is a service that does it all day.
- **Code quality.** Every number has the command that made it, and the slow parts are named.

## 14. What Milestone 11 needs

1. A new clone, an empty build folder, and every check once more.
2. The numbers above stay as they are, unless code changes.
