# Can the Windows laptop make a real Groth16 proof?

**PASS.** On 27 December 2026 it made one real Groth16 proof inside WSL2 and verified it. No dev mode, no mock.

| Item | Result |
|---|---|
| Proving time | 237 seconds |
| Peak memory | 7630 MiB of the 7642 MiB WSL had; 146 MiB of swap in use afterwards |
| GPU | not used (peak 51 MiB, its idle level) |
| Image ID | `6c9f5dfec71893e53876a1b723561da2d65cbd716e086e3d451de3ec182f0cbf` |
| Journal | `953a0cc27a4203aa9ce747ec0bf8fe065be6d416ef6457345eaf3778557f7d2f` |
| Journal digest (SHA-256 of the journal) | `26fc7619d3feb329c01e78c2217ee5242bbdff3f9c0236d592d3dd3e638bb76e` |
| Seal | 260 bytes, starts with `0x2f34b762` |
| Cycles | 7,245 user, 32,768 total, 1 segment |

The journal is the SHA-256 of the text `LedgerVM proof check`. A copy of the receipt with a changed journal, a changed seal or a changed image ID is rejected.

The receipt is in [experiments/groth16-check/artifacts](../experiments/groth16-check/artifacts). To check or repeat it, see [experiments/groth16-check](../experiments/groth16-check/README.md).

## Machine

- Windows 11, AMD Ryzen 7 5800H (16 threads), 15.4 GB RAM, NVIDIA GTX 1650 (4 GB)
- WSL 2.1.5 with a fresh Ubuntu 24.04 named `ledgervm`. By default WSL gets half the RAM.
- Docker 29.1.3 inside that Ubuntu, not Docker Desktop
- `cargo-risczero` and `r0vm` 3.2.0, RISC Zero Rust 1.97.0
- Prover image `risczero/risc0-groth16-prover:v2026-12-01.1`, digest checked against `sha256:400f9671d1d89daeb1f6e9c4f5694cb7ac4b89e8d0e13945375dca0083815ac7`

## Not tested

- A larger program. Memory was nearly full, so one may need more than WSL's default. The limit can be raised in `.wslconfig`.
- The CUDA prover (`risc0-groth16` component). Not installed.
- Checking this proof on a second machine.
- Verifying it on Stellar. That needs a verifier with 3.2.0 settings, see [upstream-findings.md](upstream-findings.md).
