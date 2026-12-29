# Making and checking proofs

## Check a proof

Any machine with [rustup](https://rustup.rs) can do this. It needs no Docker, no keys and no RISC Zero tools:

```bash
cargo run --release -p ledgervm -- verify proofs/milestone-2/proof.json
```

It prints `VALID`, or `REFUSED` and the reason. The same command checks the proofs of prices in `proofs/milestone-6`, `proofs/milestone-8` and `proofs/milestone-10`. The verifier settings are built into the program, and it accepts proofs only of the two guests named in `methods/IMAGE_ID` and `methods/price-guest/IMAGE_ID`. Nothing in the file can change either.

For a proof of prices it also prints the network, the ledgers, the pair and the prices. It refuses one whose ledgers were signed by other validators than those in `quorum-sets/`: anyone can invent validators, and a proof about them says nothing about Stellar.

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

### A proof of prices

```bash
./scripts/prove-prices.sh testnet test-data/testnet 6473657 6473660 \
  native USDC:GCZC3VUBR5SJSBTC5LNOBCL6YXEHORPVN3NWYT4MSBTJJ25VYM2X66YU my-proof
```

This writes three files into the folder `my-proof`, one after the other:

| File | What it is |
|---|---|
| `input.bin` | What the guest reads: the pair, and the ledgers with their signatures |
| `stark.json` | The proof as RISC Zero makes it first. It takes nearly all of the time, and no contract can check it |
| `proof.json` | The Groth16 proof made from that one, small enough for a contract |

`--gpu` works here too. If the run is interrupted, start the same command again: it goes on after the last finished file, and never overwrites a proof. It refuses a folder that holds the files of another request. Bad ledgers are refused before anything is written. An unfinished file ends in `.unfinished` and can be deleted.

On a CPU the first step can run out of memory. `LEDGERVM_SEGMENT_PO2=19` halves the size of the pieces a run is proved in, and `18` halves it again. That takes longer and gives the same result.

### On a GPU

The first GPU build compiles RISC Zero's GPU code for the card in that machine. That took 10 minutes on a server with 64 threads and 75 on a laptop. Later builds reuse it.

One Tesla T4 needed 35 seconds for twelve testnet ledgers and 32 minutes for 200 of mainnet, with 10,175 MiB of its memory: [all measurements](../reports/milestone-10.md#with-graphics-cards). With more than one card, `CUDA_VISIBLE_DEVICES=1` picks the second. Give each card a range and a folder of its own.

#### A small card

A card with 4 GB is enough for the first step, which takes nearly all of the time. Make the pieces smaller, and let the processor do the last step:

```bash
LEDGERVM_SEGMENT_PO2=18 ./scripts/prove-prices.sh --gpu <as above>   # writes stark.json, then may stop with an error
./scripts/prove-prices.sh <as above>                                # goes on from stark.json
```

A laptop with a GeForce GTX 1650 proved twelve testnet ledgers this way in 4 min 18 s instead of 42 minutes: [the numbers](../reports/milestone-10.md#on-the-laptops-own-graphics-card).

The prover runs on your machine. The code for RISC Zero's hosted prover is not compiled in, and neither is dev mode: with `RISC0_DEV_MODE=1` the program stops.

## The proof file

`proof.json` is version 1 of the format in `crates/proof-artifact`. Bytes are in hex. `stark.json` has the same fields where they make sense, and `receipt`, RISC Zero's own encoding of the proof with the journal, in place of `seal`, `selector`, `journal`, `journal_digest`, `trusted_setup_id` and `network_id`.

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
| `network_id` | The network the journal names. Empty if the journal names none, as in Milestone 2's proof | yes, with the journal |
| `guest_build_hash` | SHA-256 of the guest binary | no: `cargo test -p ledger-vm-host` compares it with a fresh build |
| `input_manifest_hash` | SHA-256 of the input the guest read | no: the same test does |
| `proving_metadata` | Time, cycles and machine. The prover's own notes | no |

## Limits

- **Do not protect real money with this.** On 6 December 2026 the Ethereum Foundation said the curve these proofs use, BN254, [should be treated as insecure](https://blog.ethereum.org/2026/12/06/bn254-security-warning). It published no attack. Stellar's host functions check proofs on this curve, and RISC Zero's Groth16 wrapper offers no other.
- **The setup key may rest on one person.** [L2Beat reports](https://l2beat.com/zk-catalog/risc0) that the key RISC Zero 3.2.0 uses had a single contributor. If they kept their secret, they could forge proofs. We have not checked the key ourselves.
- **A proof says nothing about its input.** The tiny guest hashes whatever it is given. The price guest checks that its ledgers were signed by validators, and publishes which ones. Whoever reads the proof has to compare them with the ones they trust: `ledgervm verify` does, with `quorum-sets/`.
- **The STARK proof does not have the first two weaknesses:** it needs no curve and no setup key. No contract on Stellar can check it, but anyone with a computer can.
