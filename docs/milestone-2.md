# Milestone 2: one real Groth16 proof, checked on another machine

28 December 2026. Goal from the brief: one real Groth16 proof (`RISC0_DEV_MODE=0`) made on x86_64 Linux, saved as a versioned file, and checked independently on the M1 Mac.

**Result:** the proof is made and saved, and two machines have checked it. The Mac has not checked it yet: that is one command, in part E.

| Item | Value |
|---|---|
| Proof file | [`proofs/milestone-2/proof.json`](../proofs/milestone-2/proof.json), made from the `payload.txt` next to it |
| Image ID | `53659d212f5a1d589a5bfa56b31b9540778c9cfe4cffcc4303a86249000827e0` |
| Journal | `f52cc8e63cf31d642b1af538324c317eefc91cd492c0624c393ddae7cbc3cf56` |
| Journal digest | `455279052d4eeb219edecfad6424be717fd6327c75fa59a0592989da7d4dced5` |
| Seal | 260 bytes, starts with `0x2f34b762` |
| Made on | an Azure server's Tesla T4, in 10 seconds |

Nothing was sent to Stellar.

## A. Completed work

| Files | Behaviour |
|---|---|
| `crates/proof-artifact` | The proof file, version 1, and every check it must pass. Uses the verifier settings built into the crate, never the file's |
| `cli` | `ledgervm verify <proof.json>`: accepts only proofs of this repository's guest. Needs no Docker, keys or network, and cannot make proofs |
| `host` | Makes the proof, checks it, and writes the file with the time, cycles, machine and peak memory. Hosted proving and dev mode are not compiled in |
| `scripts/prove.sh` | Makes a proof on the CPU, or on an NVIDIA GPU with `--gpu`, then runs the separate verifier on it |
| `scripts/setup-linux.sh` | New `--gpu` option. It can now run as an ordinary user, and it leaves an existing Docker alone |
| `methods/build.rs` | Fixed: a second checkout sharing the same target folder could not build the guest |
| `docs/proving.md` | How to check and make proofs, what each field means, and the limits |
| `docs/upstream-findings.md` | Why RISC Zero's GPU prover crashes when built fresh, and the pin that avoids it |

## B. Verification evidence

**Server:** Ubuntu 22.04, AMD EPYC 7V12 (64 threads), 433 GB RAM, Tesla T4 (16 GB), driver 610.43.02, CUDA 12.8. **Laptop:** Windows 11, running the verifier directly on Windows, without Docker or WSL.

### The proof

| Check | Result |
|---|---|
| `scripts/prove.sh --gpu`, from a clean copy of the committed code | 3 of 3 proofs valid, 10 seconds each. The first is the committed one |
| Memory for a GPU proof | 6,895 MiB on one T4; at most 8,946 MiB of RAM in use on the whole server |
| `scripts/prove.sh` on the same server's CPU | valid, 30 seconds, at most 14,636 MiB of RAM in use |
| `ledgervm verify` on the server, in a separate program | `VALID` |
| `ledgervm verify` on the laptop | `VALID` |
| `ledgervm verify` built for ARM Linux, under emulation | `VALID` |
| The journal, computed again with `sha256sum` | the same |

For comparison, the laptop needed 237 seconds for a proof of a similar size ([laptop-proof.md](laptop-proof.md)).

### Changed copies

On the laptop, one bit was changed in each byte of the proof file's main fields, one copy at a time. All 356 copies were refused, and the original was accepted.

| Changed | Copies | Reason given |
|---|---|---|
| Selector | 4 | the seal is for another verifier |
| Proof | 256 | the proof does not hold for this program and journal |
| Journal only | 32 | the journal digest is not that of the journal |
| Journal, with its digest updated to match | 32 | the proof does not hold for this program and journal |
| Image ID | 32 | a proof of another program |

### Tests and builds

| Check | Result |
|---|---|
| `scripts/check.sh` on the server, from a clean clone | passed: 28 tests, Clippy with warnings as errors, format check, contract built for `wasm32v1-none` |
| `cargo test -p proof-artifact -p ledgervm` on the laptop | 16 tests passed |
| Milestone 1's guest, built from scratch on the server | the same image ID as on the laptop |
| `RISC0_DEV_MODE=1` | the prover and the verifier both stop; no file is written |
| `scripts/setup-linux.sh`, then `scripts/prove.sh`, as an ordinary user in a clean Ubuntu 24.04 container | worked; the proof is `VALID` |
| `scripts/setup-linux.sh --gpu` as root in another clean container | worked, also when run twice; the GPU code's Rust parts then compiled there |
| Each commit that changes Rust code, checked out on its own | compiles |

The 8 tests that refuse bad proofs were first run against a version without the checks, and all 8 failed.

## C. Incomplete work

- **The Mac has not checked the proof.** The verifier compiles for Apple Silicon, and an ARM Linux build of it ran correctly under emulation. Neither is a run on a real Mac.
- No Mac has built the guest, so its image ID is confirmed on x86_64 only.
- Only this small guest has been proved: one segment of 32,768 cycles. Real ledger data will need more, and its time and memory are not known.
- The GPU path was tested on the Tesla T4 only.
- `guest_build_hash`, `input_manifest_hash` and `proving_metadata` are not covered by the proof. The first two are compared with a fresh build in `host/tests/proof.rs`.
- No automated checks run on GitHub.

## D. Security assessment

- **Not safe for real money.** The Ethereum Foundation said on 6 December 2026 that the curve these proofs use, BN254, should be treated as insecure. RISC Zero 3.2.0's setup key reportedly had one contributor. Details and sources are in [proving.md](proving.md#limits).
- **The proof says nothing about Stellar.** The guest hashes whatever it is given. The verifier refuses a file that names a Stellar network, because nothing would back the claim.
- **Old and fake proofs are refused:** RISC Zero 3.1.0's selector `0xe71e6620`, dev-mode receipts, and proofs of any other guest.
- **The GPU library is held at an older version** (`sppark` 0.1.12). That affects making proofs, not checking them: the verifier does not contain it.
- The host no longer contains the code for RISC Zero's hosted prover, which removed 86 packages.

## E. Reproduction

Check the proof on any machine with [rustup](https://rustup.rs), including an M1 Mac:

```bash
cargo run --release -p ledgervm -- verify proofs/milestone-2/proof.json
```

Make a new one on x86_64 Linux with Docker running:

```bash
./scripts/setup-linux.sh              # once; add --gpu for an NVIDIA GPU
./scripts/prove.sh proofs/milestone-2/payload.txt my-proof.json
./scripts/check.sh                    # every test
```

A new proof has a different seal each time, because Groth16 proofs contain random numbers. The image ID and journal stay the same.

## F. Next milestone

**Milestone 3:** our own copy of Nethermind's Stellar verifier with RISC Zero 3.2.0's settings, and a small consumer contract, both on Stellar testnet. It must accept this proof and refuse a changed seal and a changed selector.

- **Needs:** a testnet account, and Nethermind's verifier with all its settings replaced. Its own guide names three of them, and changing only those gives the wrong selector.
- **Main risk:** whether the check fits Stellar's limits for one transaction. That has not been measured.
- **No GPU or server needed.** It uses the proof made here.
