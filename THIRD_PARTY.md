# Third-party code and data

LedgerVM uses the work of others. This page lists what was copied into this repository, and the main libraries it is built with.

## Copied into this repository

### Nethermind's Groth16 verifier

| | |
|---|---|
| Folder | [`contracts/groth16-verifier`](contracts/groth16-verifier) |
| From | `contracts/groth16-verifier` in [NethermindEth/stellar-risc0-verifier](https://github.com/NethermindEth/stellar-risc0-verifier) |
| Commit | `e8ff6ea202db195352c0141ecc533ff649393fe4` |
| Licence | Apache-2.0, in [`contracts/groth16-verifier/LICENSE`](contracts/groth16-verifier/LICENSE). Upstream has no `NOTICE` file |

What we changed:

- `parameters.json`: the settings of RISC Zero 3.2.0 in place of 3.0.0's. These are the version, the control root, the control ID and the verifying key.
- `src/test.rs`: a proof made by RISC Zero 3.2.0 in place of upstream's.
- `README.md` is ours. All other files are unchanged.

The RISC Zero 3.0.0 proof in `contracts/consumer_twap/tests/submit.rs` comes from the tests of the same repository, at the same commit and under the same licence.

### RISC Zero's verifier settings

The values in `parameters.json` are those of [RISC Zero 3.2.0](https://github.com/risc0/risc0/tree/v3.2.0), Apache-2.0, Copyright 2025 RISC Zero, Inc. The verifying key is in its `risc0-groth16` library, version 3.0.7.

### Data

| Data | From |
|---|---|
| Ledgers in `test-data` (`.xdr` files) | The history archives of the Stellar Development Foundation, history.stellar.org. [`test-data/README.md`](test-data/README.md) says which ones |
| `horizon-trades.json` in `test-data` | The foundation's public servers, horizon.stellar.org and horizon-testnet.stellar.org |
| `quorum-sets/testnet.json` | Settings published with [stellar-core v30.0.0](https://github.com/stellar/stellar-core/blob/v30.0.0/docs/stellar-core_testnet.cfg), Apache-2.0 |
| `quorum-sets/pubnet.json` | Settings published in [stellar/packages](https://github.com/stellar/packages/blob/54046c5c4f9b5804924ed6b3215d452e3909fa16/docs/examples/pubnet-validator-full/stellar-core.cfg), Apache-2.0 |

The ledgers and trades are public records of the Stellar network.

## Main libraries

Cargo downloads these when you build. They are not in this repository.

| Library | Version | Licence | Used for |
|---|---|---|---|
| [risc0-zkvm](https://github.com/risc0/risc0) | 3.2.0 | Apache-2.0 | Running guests, making and checking proofs |
| [risc0-build](https://github.com/risc0/risc0) | 3.0.8 | Apache-2.0 | Building the guests |
| [risc0-groth16](https://github.com/risc0/risc0) | 3.0.7 | Apache-2.0 | Checking Groth16 proofs |
| [risc0-interface, build-utils](https://github.com/NethermindEth/stellar-risc0-verifier) | commit `e8ff6ea` | Apache-2.0 | The verifier contract and its callers |
| [soroban-sdk](https://github.com/stellar/rs-soroban-sdk) | 25.3.2 | Apache-2.0 | The contracts |
| [stellar-xdr](https://github.com/stellar/rs-stellar-xdr) | 30.0.0 | Apache-2.0 | Reading Stellar's data |
| [ed25519-dalek](https://github.com/dalek-cryptography/curve25519-dalek) | 2.2.0 | BSD-3-Clause | Checking validators' signatures |
| [curve25519-dalek](https://github.com/risc0/curve25519-dalek), RISC Zero's version | 4.1.3, commit `385adda` | BSD-3-Clause | The same, inside the guests |
| [sha2](https://github.com/risc0/RustCrypto-hashes), RISC Zero's version | 0.10.9, commit `8631fab` | MIT or Apache-2.0 | Hashing, inside the guests |
| [crypto-bigint](https://github.com/risc0/RustCrypto-crypto-bigint), RISC Zero's version | 0.5.5, commit `3ab63a6` | Apache-2.0 or MIT | Used by curve25519-dalek |
| [sha2](https://github.com/RustCrypto/hashes) | 0.10.9 | MIT or Apache-2.0 | Hashing, everywhere else |
| [ark-bn254, ark-ec, ark-ff, ark-serialize](https://github.com/arkworks-rs/algebra) | 0.5.0 | MIT or Apache-2.0 | Preparing the verifier contract's key |
| [serde](https://github.com/serde-rs/serde) | 1.0.230 | MIT or Apache-2.0 | Reading and writing files |
| [serde_json](https://github.com/serde-rs/json) | 1.0.157 | MIT or Apache-2.0 | The same, for JSON |
| [anyhow](https://github.com/dtolnay/anyhow) | 1.0.105 | MIT or Apache-2.0 | Error messages |
| [hex](https://github.com/KokaKiwi/rust-hex) | 0.4.3 | MIT or Apache-2.0 | Hexadecimal text |
| [sppark](https://github.com/supranational/sppark) | 0.1.12 | Apache-2.0 | Proving on a GPU, only with the `cuda` feature |

## Libraries with other terms

All other libraries can be used under MIT, Apache-2.0 (three with the LLVM exception), BSD, 0BSD, ISC, Zlib, Unicode or Unlicense terms. These cannot:

| Library | Licence | Where it is used |
|---|---|---|
| malachite 0.4.22 (five packages) | LGPL-3.0-only | The host program, only with the `cuda` feature |
| option-ext 0.2.0 | MPL-2.0 | The host program and the build scripts |
| fastrlp 0.3.1 and 0.4.0 | MPL-2.0 | Named in the main lockfile, as an optional part of another library |
| webpki-roots 1.0.12 | CDLA-Permissive-2.0 | The host program in `experiments/groth16-check` |

None of them is in a guest, in a contract or in the `ledgervm` program. Anyone who passes on a host program built with `cuda` has to follow the LGPL for malachite.

## The full list

Seven lockfiles fix the version of every library. This prints them with their licences, for one workspace at a time:

```bash
cargo tree --locked --workspace --all-features --target all \
  --prefix none --format '{p} {l}' | sed 's/ (\*)$//' | sort -u
```

Run it in the root folder, `contracts`, `methods/guest`, `methods/stellar-guest`, `methods/price-guest`, `experiments/groth16-check` and `experiments/groth16-check/methods/guest`. It downloads the libraries it does not find on your machine. The lockfiles name some more that these builds do not use, so they are not printed.
