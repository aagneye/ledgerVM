# Milestone 6: a real proof of the price guest

28 December 2026. Goal from the brief: prove the final guest of Milestone 5 with RISC Zero 3.2.0, keep the STARK proof from before the last step, make the Groth16 proof that a contract can check, and check both with a program that cannot make one.

## 1. Verdict: PASS

The proof was made on the laptop's processor on 28 December. The brief also asks for one on the Azure server with its graphics card. That costs money, so it had to wait for the owner's yes, which came on 29 December. The server then proved the same ledgers in 23 seconds instead of 24 minutes, and the result says the same: [section 6](#on-the-azure-server).

## 2. The proofs

Both are about testnet ledgers 6473657 to 6473660: XLM in a test USDC, 0.25125630000563 as TWAP and as VWAP.

| | STARK proof | Groth16 proof |
|---|---|---|
| File | [`stark.json`](../proofs/milestone-6/testnet-6473657-6473660/stark.json) | [`proof.json`](../proofs/milestone-6/testnet-6473657-6473660/proof.json) |
| SHA-256 of the file | `ae5927b69c669601d81d72718f1c14d4ecca9621acf58fa6570677a695fc1237` | `aba57e298587cb3c5b7453e7afea31b94214224b0e9f27f8735332bc90024a90` |
| Size of the proof itself | 223,759 bytes, with the journal | 260 bytes, plus 292 for the journal |
| Who can check it | any computer | any computer, and a contract on Stellar |

| | |
|---|---|
| Image ID | `e70c5bca23e571e18a138f2b9c3b50d21af462ec499782ccf82d8e41263d0ddc`, the one Milestone 5 recorded |
| Journal digest | `083ba95d04af9a08e86470c2d6e66da2a028f5ddc4363b93663286852e26fcd5`, the same as in Milestone 5's run without a proof |
| Input | SHA-256 `75e9c56339a7161d17ad0d8f9cd035f787ebb453cc9986eac85a2eb19a7481e8`, 32,504 bytes. A test makes it again from `test-data/testnet` |
| Seal | begins with `2f34b762`, RISC Zero 3.2.0 |

## 3. Commits

The work began after commit `7d0b9eb`, the end of Milestone 5. The code ends at `b8b532d`. This report was added later, because its tests ran together with the next milestones.

| Commit | What |
|---|---|
| `b8a89ad` | check STARK proofs, and proofs that name a network |
| `d0b27e1` | verify proofs of prices and show what they say |
| `8e0862a` | prove prices in two steps that can be resumed |
| `f80bfa4` | explain how to make and check a proof of prices |
| `b8b532d` | the real proof, and the tests on it |

[Section 14](#14-files) lists the files.

## 4. What was built

- **Two steps, each with its own file.** The first proves the run and writes `stark.json`. The second turns that into `proof.json`, small enough for a contract. If the second fails, it is repeated from the file. `host/src/prover.rs`
- **A run that can be interrupted.** `scripts/prove-prices.sh` goes on after the last finished file. A file gets its name only when it is complete, and a finished proof is never overwritten. Before the expensive part the guest runs once without a proof, so bad ledgers are refused in seconds.
- **`ledgervm verify` knows both guests and both kinds of proof.** It prints the network, the ledgers, the pair and the prices. It refuses a proof about validators that are not in `quorum-sets/`: anyone can invent validators, and a proof about them is valid and worthless.
- **The proof file's `network_id`** has to be the network in the journal. Until now it had to be empty.
- **`docs/proving.md`** says how to make and check a proof of prices.

The guest, its image ID, journal version 2 and Milestone 2's proofs were not touched.

## 5. Independent verification

The program that checks proofs contains no prover. It was built twice, on two systems, and both say `VALID` to both files:

- **On Linux**, the machine that made them, as the last step of the script.
- **On Windows**, from a new clone of the GitHub repository at `b8b532d` with an empty build folder. It had never seen the prover's files. Rust's download cache was not empty.

| On Windows, release build | Time for the whole command |
|---|---|
| `proof.json`, Groth16 | 0.46 s the first time, which includes loading the program |
| `stark.json` | 0.18 s |
| Milestone 2's two proofs | 0.15 s each, still valid |

Both systems are on the same laptop. On 29 December the Azure server, a second computer, checked both files too: `VALID`.

What it prints agrees with Milestone 5's run without a proof: the same 292 bytes of journal, and the same prices. With `RISC0_DEV_MODE=1`, RISC Zero's switch for fake proofs, the program stops and checks nothing.

## 6. What it costs

One run on the Windows laptop, in WSL2: AMD Ryzen 7 5800H, 16 threads, 7,642 MiB of memory for Linux, no GPU. `LEDGERVM_SEGMENT_PO2=19`. Other programs were being compiled at the same time, so an idle laptop would be faster.

| | STARK step | Groth16 step | Both |
|---|---|---|---|
| Time | 1,274 s | 157 s | 23 min 53 s |
| Most memory in use on all of Linux | 5,563 MiB | 7,619 MiB | |

- 2,362,090 cycles of work, 2,883,584 with padding, in 6 pieces.
- **Four ledgers are about 20 seconds of testnet.** So this laptop proves about 70 times slower than ledgers close.
- An earlier attempt was stopped after 14 minutes, because the laptop's disk was nearly full. It left no broken file, and the second attempt started from the beginning.

### On the Azure server

29 December 2026, with the code of `ff12313`, built from nothing: Ubuntu 22.04, AMD EPYC 7V12 with 64 threads, 433 GB of memory, four Tesla T4 with driver 610.43.02 and CUDA 12.8. One proof uses one card. The disk was checked first: 2.6 TB were free on the server's scratch disk, and everything was put there.

```bash
./scripts/prove-prices.sh --gpu testnet test-data/testnet 6473657 6473660 \
  native USDC:GCZC3VUBR5SJSBTC5LNOBCL6YXEHORPVN3NWYT4MSBTJJ25VYM2X66YU my-proof
```

| The same four ledgers | Laptop, no graphics card | Server, one Tesla T4 |
|---|---|---|
| STARK step | 1,274 s | 15 s |
| Groth16 step | 157 s | 8 s |
| Both | 23 min 53 s | 23 s |
| The whole command, with reading the ledgers and checking the proofs | not timed | 34 s |
| Most memory in use on the card | none | 10,171 MiB |
| Most memory in use on the computer | 7,619 MiB | 8,050 MiB, with two other proofs beside it |

- We ran it twice. Both runs took 15 and 8 seconds.
- **The proof says the same as the laptop's:** the same image ID, the same 292 bytes of journal, digest `083ba95d04af9a08e86470c2d6e66da2a028f5ddc4363b93663286852e26fcd5`, and the same seal version, `2f34b762`. The laptop's own verifier says `VALID` to it.
- The proofs above stay as they are. The server's copies are not in this repository, because they prove the same thing.
- Longer ranges, mainnet and four cards at once are in [Milestone 10](milestone-10.md#with-graphics-cards).

## 7. Refused

| Tried | Answer |
|---|---|
| One bit changed in every 1,000th byte of the STARK proof, 224 copies | refused |
| Another price written into the STARK proof's journal | refused |
| The proof relabelled as that of the tiny guest | refused |
| Copies of the Groth16 proof with one field changed: seal, selector, journal, digest, image ID, release, setup, network, version | refused, each with its own reason |
| A proof about validators that nobody approved | refused by the command, whatever the proof says |
| The input of other ledgers with this STARK proof | refused before the Groth16 step |
| A STARK file cut in half, or one whose input hash was changed | refused before the Groth16 step |

A review of the new code found five more things. For the first three, a test failed before the repair and passes since. The last two were found by reading, and have tests now:

| Found | Repaired |
|---|---|
| A file that is no proof could clear the terminal and print its own "VALID", because the error message repeated text from the file | The message now gives only the line and the column |
| A file of 900 kB with receipts inside receipts ended the checker with a stack overflow | The kind of receipt is checked before the rest is read |
| RISC Zero ignores some of the highest bits in a Groth16 proof, so our command also accepted other spellings of the same proof. Nothing false can be proved that way | Only the plain spelling is accepted |
| Going on with a folder that held another request's files would have proved the old request | The folder is refused |
| `prove` overwrote a finished proof | It refuses, like `prove-prices` |

## 8. Tests

`scripts/check.sh` on Linux, at commit `6f2c8de`: **230 passed, 0 failed, 0 skipped.** The Azure server gave the same on 29 December, with the final code. That commit also has the code of Milestones 7 and 8 and the random tests of Milestone 9, so this one run covers all earlier milestones too. It built the three guests in their container and compared their image IDs with the recorded ones.

The tests on proofs are these:

| Tests | Passed | What they look at |
|---|---|---|
| `crates/proof-artifact/tests/artifact.rs`, `stark.rs` | 18 | Every field of both kinds of proof file |
| `cli/tests/verify.rs` | 4 | The command itself, on real and on changed files |
| `host/tests/price_proof.rs` | 3 | Both committed proofs, against the guest built on that machine and Milestone 5's journal |
| `host/tests/proof.rs` | 2 | Milestone 2's proofs, unchanged |
| `host/tests/commands.rs` | 4 | Interrupted runs, folders of another request, and existing proofs |

## 9. Limitations

- **The curve and the setup key.** The Groth16 proof uses BN254, which should be treated as insecure, and RISC Zero's setup key reportedly had one contributor. [proving.md](../docs/proving.md#limits) has the sources. The STARK proof has neither weakness, but no contract can check it.
- **A proof shows that the calculation is right, not that the price is good.** Milestone 5's [list](milestone-5.md#16-limitations-and-security-risks) still applies. The contract of Milestone 7 sets the limits.
- No Mac has checked a proof yet.
- Nobody outside the project has audited any of this.

## 10. Reproduction

Check the committed proofs on any computer with [rustup](https://rustup.rs), without Docker:

```bash
cargo run --release --locked -p ledgervm -- verify proofs/milestone-6/testnet-6473657-6473660/stark.json
cargo run --release --locked -p ledgervm -- verify proofs/milestone-6/testnet-6473657-6473660/proof.json
```

Make one, on Ubuntu 24.04, x86_64 or WSL2, with about 20 GB of free disk:

```bash
./scripts/setup-linux.sh
LEDGERVM_SEGMENT_PO2=19 ./scripts/prove-prices.sh testnet test-data/testnet 6473657 6473660 \
  native USDC:GCZC3VUBR5SJSBTC5LNOBCL6YXEHORPVN3NWYT4MSBTJJ25VYM2X66YU my-proof
```

Compare the committed proofs with the guest built on that machine, and with the prices worked out without a proof:

```bash
cargo test --locked -p ledger-vm-host --test price_proof
```

## 11. Every requirement

| # | Asked for | Status | Evidence |
|---|---|---|---|
| 1 | Verify the final Milestone 5 source and image ID | PASS | The guest built here has the ID in `methods/price-guest/IMAGE_ID` |
| 2 | Keep all identities of Milestones 2 and 4 | PASS | No file of those guests or proofs changed since `7d0b9eb`, and the tests compare all three IDs |
| 3 | Check the Azure server's disk before using it | PASS | 2.6 TB free on the scratch disk. The system disk is 96% full and was not used |
| 4 | Use the Azure server and its Tesla T4 | PASS | [Section 6](#on-the-azure-server) |
| 5 | Verify the RISC Zero 3.2.0 proving settings | PASS | Versions are pinned, and the seals from the processor and from the graphics card begin with 3.2.0's selector |
| 6 | Make the STARK proof | PASS | 1,274 s on the laptop, 15 s on the server |
| 7 | Save it on its own, before the last step | PASS | `stark.json` is written before the Groth16 step starts |
| 8 | Make the Groth16 proof | PASS | 157 s on the laptop, 8 s on the server |
| 9 | Verify it independently | PASS | [Section 5](#5-independent-verification) |
| 10 | Verify it from a clean environment | PASS | A new clone, built from nothing, on another operating system |
| 11 | CPU as a fallback | PASS | The proofs in this repository were made on a CPU |
| 12 | Measure time, memory, GPU memory, proof size and verification time | PASS | Sections 2, 5 and 6 |
| 13 | Refuse invalid and corrupted proofs | PASS | [Section 7](#7-refused) |
| 14 | Confirm the journal's digest and the public values | PASS | Equal to Milestone 5's, compared by a test |
| 15 | Fixed file names. Never overwrite Milestone 2's proofs | PASS | The prover refuses to overwrite any proof, and a test tries it |

## 12. For the four scores

Only what can be checked in the repository:

- **Working product.** A real proof of prices from ledgers that Stellar's validators signed, and one command that checks it.
- **Innovation.** The proof covers the whole way from the validators' signatures to the price. Nobody has to trust the machine that made it.
- **Market fit.** A contract can only use a price if it can check it cheaply. This is the file it checks. Milestone 7 builds that contract.
- **Code quality.** The program that checks proofs cannot make them, takes no setting from the file, and gives one reason for each refusal.

## 13. What Milestone 7 needs

1. The file `proof.json` of this milestone: a contract has to accept exactly this one.
2. A contract that reads journal version 2 and makes every check in [prices.md](../docs/prices.md#what-a-contract-has-to-check).
3. The contract from Milestone 3 stays as it is.
4. Permission before anything is put on testnet.

## 14. Files

New:

- `proofs/milestone-6/testnet-6473657-6473660/stark.json`, `proof.json`
- `crates/proof-artifact/src/stark.rs`, `tests/stark.rs`
- `cli/src/prices.rs`
- `host/src/input.rs`, `host/src/prover.rs`, `host/tests/commands.rs`, `host/tests/price_proof.rs`
- `scripts/prove-prices.sh`, `scripts/groth16-image.sh`

Changed: `Cargo.lock`, `cli/Cargo.toml`, `cli/src/main.rs`, `cli/tests/verify.rs`, `crates/proof-artifact/Cargo.toml`, `src/lib.rs` and `tests/artifact.rs`, `docs/proving.md`, `host/Cargo.toml`, `host/examples/prices.rs`, `host/src/lib.rs` and `main.rs`, `scripts/prove.sh`, `README.md`, `reports/milestone-status.md`

Not changed: every guest, every image ID, the shared libraries the guests use, both contracts, and `proofs/milestone-2`.
