# Milestone 1: workspaces, pinned tools, a guest with a fixed image ID

27 December 2026. Goal from the brief: split workspaces, pinned toolchains, and a trivial guest that compiles deterministically with a documented `IMAGE_ID`.

**Image ID:** `53659d212f5a1d589a5bfa56b31b9540778c9cfe4cffcc4303a86249000827e0`

Checked on one machine. No proof was made and nothing was sent to Stellar.

## A. Completed work

| Files | Behaviour |
|---|---|
| `rust-toolchain.toml` | Host Rust 1.101.0, with the `wasm32v1-none` target |
| `crates/ledger-vm-core` | The input format: a 4-byte big-endian length, then exactly that many bytes, at most 1 MiB. Anything else is refused |
| `methods` | Builds the guest in RISC Zero's builder image, pinned by digest. `IMAGE_ID` records the result |
| `methods/guest` | Publishes the SHA-256 of the tag `ledgervm/m1/echo/v1` followed by the input's payload |
| `host` | Runs the guest without proving, and prints the image ID |
| `contracts/consumer_twap` | Soroban contract with one function, `journal_digest`: the SHA-256 of the bytes it is given. Its own workspace, `soroban-sdk` 25.3.1 |
| `scripts/setup-linux.sh`, `scripts/check.sh` | Install the tools; run every check |
| `docs/guest-build.md` | How the guest is built and why the ID should not change |

## B. Verification evidence

All on the Windows laptop, in a fresh Ubuntu 24.04 under WSL2.

| Check | Result |
|---|---|
| `scripts/setup-linux.sh` on the fresh Ubuntu | exit code 0, about 6 minutes |
| `scripts/check.sh` | all passed: 5 tests in the shared crate, 4 guest tests, 1 contract test, Clippy with warnings as errors, format check, contract built for `wasm32v1-none` |
| Second clean build: new clone in another folder, empty Docker build cache | same image ID, 4 guest tests passed |

Each test was seen to fail before its code existed: 4 of the 5 input-format tests against an empty parser, the contract test against a function returning zeros, and all 4 guest tests against a guest that published nothing.

The host builds had debug info turned off to save disk. That setting does not reach the guest build, which runs inside the container.

## C. Incomplete work

- Milestone 0 is not finished. The source and data audit is the Mac's part and has not been pushed. Milestones 3 and 4 need its answers.
- The image ID has been checked on one machine only. Nothing has been built on macOS or Apple Silicon.
- No automated checks run on GitHub.
- The folders for later milestones (ledger authentication, market data, verifier, command-line tool, web page) and the root documents are not there yet.

## D. Security assessment

- The guest proves nothing about Stellar. It hashes whatever it is given.
- The contract checks no proof, stores nothing, holds no funds and is not deployed.
- Input in the wrong format stops the guest, so there is no result to prove.
- The builder image is pinned by digest and the guest builds with its lockfile (`--locked`).
- The setup script runs the official rustup and RISC Zero installers straight from the web. The tool versions are pinned; the installer scripts are not.
- `soroban-sdk` 25.3.1 includes the fix for CVE-2026-32322.
- Keep `contracts/Cargo.lock`. A fresh resolve picks `ed25519-dalek` 3.0.0, which does not compile with `soroban-env-host` 25.0.1.
- No keys or secrets are in the repository.

## E. Reproduction

On Ubuntu 24.04, x86_64 or WSL2, as root, with about 20 GB of free disk (the repository is private, so you need access):

```bash
git clone https://github.com/aagneye/ledgerVM.git
cd ledgerVM
./scripts/setup-linux.sh
./scripts/check.sh
```

`check.sh` fails if the guest's image ID differs from `methods/IMAGE_ID`. For macOS, which is untried, see [guest-build.md](guest-build.md).

## F. Next milestone

**Milestone 2:** one real Groth16 proof of this guest (`RISC0_DEV_MODE=0`), made on x86_64 Linux, saved as a versioned file, and checked independently on the M1 Mac.

- **Depends on:** the Mac, for the second check; the prover image (a 2.7 GB download); disk space. The Linux setup used here was removed to free the disk, so it has to be made again. The laptop has 21 GB free, so the builder image has to be removed before the prover image is downloaded, or more space freed.
- **Risks:** memory. The tiny test proof used almost all of WSL's 7.6 GB, so a larger guest may need the limit raised in `.wslconfig`. Checking a proof on the Mac has not been tried.
- **Effort:** about an hour on the laptop, mostly downloads and proving.

Work stops here until Milestone 2 is approved.
