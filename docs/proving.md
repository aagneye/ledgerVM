# Making and checking proofs

## Check a proof

Any machine with [rustup](https://rustup.rs) can do this. It needs no Docker, no keys and no RISC Zero tools:

```bash
cargo run --release -p ledgervm -- verify proofs/milestone-2/proof.json
```

It prints `VALID`, or `REFUSED` and the reason. The verifier settings are built into the program, and it accepts proofs only of the guest named in `methods/IMAGE_ID`. Nothing in the file can change either.

If the build fails on Windows with an error about `_Unwind_Resume`, an old MinGW comes first on `PATH`. Take it off `PATH` and try again.

To check what the proof says, compute the journal yourself and compare it with the one printed:

```bash
(printf 'ledgervm/m1/echo/v1'; cat proofs/milestone-2/payload.txt) | sha256sum   # macOS: shasum -a 256
```

## Make a proof

Only on x86_64 Linux: RISC Zero's Groth16 prover does not run on Apple Silicon. Docker must be running, because the guest is built in a container.

```bash
./scripts/setup-linux.sh                            # once
./scripts/prove.sh my-payload.txt my-proof.json
```

On an NVIDIA GPU, with the driver and the CUDA toolkit already installed:

```bash
./scripts/setup-linux.sh --gpu                      # once
./scripts/prove.sh --gpu my-payload.txt my-proof.json
```

Run the setup as the user who will make proofs, without `sudo`. It puts Rust and the RISC Zero tools in that user's home folder, and asks for `sudo` itself to install system packages. The same user must be allowed to use Docker.

The first GPU build compiles RISC Zero's GPU code for the card in that machine, which is slow. Later builds reuse it.

The prover runs on your machine. The code for RISC Zero's hosted prover is not compiled in, and neither is dev mode: with `RISC0_DEV_MODE=1` the program stops.

## The proof file

`proof.json` is version 1 of the format in `crates/proof-artifact`. Bytes are in hex.

| Field | What it is | Checked by `verify` |
|---|---|---|
| `schema_version` | Version of this format | yes |
| `image_id` | The guest that ran | yes, by the proof |
| `seal` | What a contract receives: the selector, then the 256-byte proof | yes, by the proof |
| `selector` | First 4 bytes of the verifier's settings: `2f34b762` for RISC Zero 3.2.0 | yes |
| `journal` | What the guest published | yes, by the proof |
| `journal_digest` | SHA-256 of the journal | yes |
| `risc0_version` | The release that made it | yes |
| `trusted_setup_id` | Digest of the Groth16 verifying key | yes |
| `network_id` | The Stellar network the input came from. Must be empty for now | yes |
| `guest_build_hash` | SHA-256 of the guest binary | no: `cargo test -p ledger-vm-host` compares it with a fresh build |
| `input_manifest_hash` | SHA-256 of the input the guest read | no: the same test does |
| `proving_metadata` | Time, cycles and machine. The prover's own notes | no |

## Limits

- **Do not protect real money with this.** On 6 December 2026 the Ethereum Foundation said the curve these proofs use, BN254, [should be treated as insecure](https://blog.ethereum.org/2026/12/06/bn254-security-warning). It published no attack. Stellar's host functions check proofs on this curve, and RISC Zero's Groth16 wrapper offers no other.
- **The setup key may rest on one person.** [L2Beat reports](https://l2beat.com/zk-catalog/risc0) that the key RISC Zero 3.2.0 uses had a single contributor. If they kept their secret, they could forge proofs. We have not checked the key ourselves.
- **A proof says nothing about its input.** This guest hashes whatever it is given. Checking that data really comes from Stellar is Milestone 4.
