# Groth16 proof check

One small guest program (SHA-256 of a short string), proved with RISC Zero 3.2.0 into a real Groth16 proof. It answers one question: can this machine prove at all?

The host accepts a receipt only if all of these hold:

- it is a Groth16 receipt (dev mode is compiled out);
- its selector is `0x2f34b762`, and not the old `0xe71e6620`;
- it verifies against the guest's image ID, and the journal is the expected digest;
- a copy with a changed journal, and a copy with a changed seal, are both rejected.

## Prove (Linux x86_64 with Docker, including WSL2)

```bash
./setup.sh   # once, as root: build tools, Docker, Rust, RISC Zero 3.2.0
./run.sh     # writes artifacts/receipt.json and artifacts/proof.json
```

`run.sh` starts Docker if it is not running, pulls the prover image and checks its digest.

## Check the proof on another machine (no Docker, no proving)

Works on macOS too. It checks the proof against the image ID in `artifacts/proof.json`. It also builds the guest locally and says whether that machine gets the same image ID, which can differ without a Docker build.

Needs Rust and `rzup` ([install](https://dev.risczero.com/api/zkvm/install)). Then, in this folder:

```bash
rzup install rust
cargo run --release -p host -- verify artifacts
```
