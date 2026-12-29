# Building the guests

The three guests are built inside RISC Zero's builder image, so the same source should give the same image ID on every machine.

| Part | Pinned to |
|---|---|
| Builder image | `risczero/risc0-guest-builder:r0.1.97.0` by digest, in `methods/build.rs` |
| Guest compiler | RISC Zero Rust 1.97.0, inside that image |
| Guest dependencies | `Cargo.lock` in each guest's folder, built with `--locked` |
| `risc0-zkvm`, `risc0-build` | 3.2.0, 3.0.8 |

Each guest has an image ID of its own, and an older one stays when a newer one is added:

| Guest | Since milestone | Journal | Image ID is in | Proofs and contracts |
|---|---|---|---|---|
| Tiny guest, `methods/guest` | 1 | the hash of its input | [`methods/IMAGE_ID`](../methods/IMAGE_ID) | the proofs in `proofs/milestone-2`, and the contract on testnet |
| Stellar guest, `methods/stellar-guest` | 4 | [version 1](trust-model.md#the-journal-of-the-stellar-guest-version-1) | [`methods/stellar-guest/IMAGE_ID`](../methods/stellar-guest/IMAGE_ID) | none yet |
| Price guest, `methods/price-guest` | 5 | [version 2](prices.md#the-journal-version-2) | [`methods/price-guest/IMAGE_ID`](../methods/price-guest/IMAGE_ID) | the proofs of prices in `proofs`, and [the price contract on testnet](price-consumer.md#one-on-testnet) |

A test fails if a build gives any other image ID. If one changes, find out why, then record the new one. A guest's changes with any code it uses, even if a line only moves: the program holds the line numbers of its checks. For the Stellar guest that is `crates/stellar-auth` and `crates/ledger-vm-core`, and for the price guest also `crates/sdex-prices` and `crates/price-journal`. The tiny guest's must not change: the committed proofs and the contract on testnet belong to it.

The Stellar guest and the price guest were each built twice on the Windows laptop (WSL2, Ubuntu 24.04), from different folders and with an empty build cache, with the same ID.

The tiny guest was checked on two machines, which gave the same ID:

- a Windows laptop (WSL2, Ubuntu 24.04): two clean builds, from different folders and with an empty build cache
- an Azure server (Ubuntu 22.04, AMD EPYC): one clean build

Both are x86_64. No Mac has built it yet.

## Ubuntu x86_64, including WSL2

```bash
./scripts/setup-linux.sh   # once; asks for sudo to install packages
./scripts/check.sh
```

The first run downloads the builder image (1.7 GB). Allow about 20 GB of free disk.

## macOS

Not tried yet. It needs Docker Desktop, rustup and rzup. The image is linux/amd64, so Apple Silicon runs it emulated.

```bash
rzup install rust 1.97.0
rzup install r0vm 3.2.0
cargo test --workspace
```
