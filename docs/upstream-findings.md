# Upstream findings (Milestone 0, partial)

Checked on 27 and 28 December 2026 against public sources. Anything not written here has not been checked.

## Short version

1. Use **RISC Zero 3.2.0** (15 December 2026). Earlier versions can be made to accept false proofs.
2. **Nethermind's Stellar verifier still has RISC Zero 3.0.0 settings.** It cannot check 3.2.0 proofs, and it is open to the forged ones. `contracts/groth16-verifier` is our copy with the new settings.
3. Its manifest asks for `soroban-sdk` 25.1.0, which is affected by CVE-2026-32322. Its lockfile has 25.3.0, which is not. We use 25.3.2.
4. Boundless, the hosted proving service, is archived. We prove on our own machines.

## RISC Zero

- Latest release: [v3.2.0](https://github.com/risc0/risc0/releases/tag/v3.2.0), published 2026-12-15, commit `31f6d18c3aac`.
- It fixes [GHSA-2hwm-f3w3-mqh4](https://github.com/risc0/risc0/security/advisories/GHSA-2hwm-f3w3-mqh4): three soundness bugs, each enough to prove a false statement. Groth16 and on-chain verifiers are affected. The release also names GHSA-ch2h-hq7p-7w22 (zirgen) and GHSA-q269-jqj2-29mg (risc0-ethereum).
- New trusted setup `2026-12-01.1` with a new verifying key (`risc0-groth16` 3.0.7).
- Selector for 3.2.0: `0x2f34b762`. The old `0xe71e6620` accepts forged receipts.
- Settings, from `risc0/circuit/recursion/src/control_id.rs` lines 54 to 59:
  - control root `361e9e5b78c94f38bce5bb51b4c8c0464ade2e6b1a57500bb857a33443d0d775`
  - BN254 identity control ID `1b90cf3d85c89ffd1c5f66fa9749337ac1993615888ba7f92b0cb59a01369706`
- Crates named by the release: `risc0-zkvm` 3.2.0, `risc0-build` 3.0.8, `risc0-groth16` 3.0.7, circuits 4.2.0.
- Also relevant: [GHSA-g6qg-9j8p-7j87](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87) (a substituted claim is accepted, fixed in 3.1.0) and CVE-2025-61588 (code execution in the guest, fixed in 2.3.2 and 3.0.3).
- Prover image used without a CUDA GPU: `risczero/risc0-groth16-prover:v2026-12-01.1`, linux/amd64 only, 2.7 GB compressed, digest `sha256:400f9671d1d89daeb1f6e9c4f5694cb7ac4b89e8d0e13945375dca0083815ac7` (Docker Hub; the tag is named in `risc0/groth16/src/prove/docker.rs`).

### Proving on a GPU (checked 28 December 2026)

RISC Zero's documents do not list the Tesla T4. It works, with one library held back.

- **The crash.** Built fresh, 3.2.0 makes the main proof on the GPU and then dies in the Groth16 step: `gpu_t.cuh:158 failed: "an illegal memory access was encountered"`. It is reported for other cards too, in [risc0#3785](https://github.com/risc0/risc0/issues/3785), which is still open.
- **The cause.** The step reads `preprocessed_coeffs.bin` in 48-byte records. RISC Zero asks for `sppark` 0.1.12 or later, so a fresh build picks 0.1.16. Measured on the T4: a record takes 48 bytes with `sppark` 0.1.12 and 0.1.14, and 64 with 0.1.16, because its 256-bit numbers moved from 16-byte to 32-byte alignment. The GPU then reads from the wrong places. A comment on the report explains the same thing.
- **What we do.** `host/Cargo.toml` pins `sppark` 0.1.12, the version in RISC Zero 3.2.0's own lockfile. This cannot weaken a proof: the verifier does not use `sppark`, and it refuses a wrong proof whoever made it.
- **Extra tools it needs:** `protoc`, `libclang`, the CUDA toolkit (tested with 12.8), and the `risc0-groth16` 0.3.0 component. `scripts/setup-linux.sh --gpu` installs all but the toolkit.

## Nethermind `stellar-risc0-verifier`

Commit `e8ff6ea202db` (2026-04-11). Its README says it has not been audited.

| Item | Value in the repository |
|---|---|
| `parameters.json` version | `3.0.0` |
| control root | `a54dc85ac99f851c92d7c96d7318af41dbe7c0194edfcc37eb4d422a998c1f56` |
| BN254 control ID | `04446e66d300eb7fb45c9726bb53c793dda407a62e9601618bb43c5c14657ac0` |
| `soroban-sdk` | `25.1.0` in `Cargo.toml`, 25.3.0 in `Cargo.lock` |

- `contracts/groth16-verifier/build.rs` derives the selector and the verifying key from `parameters.json` at build time. To upgrade: replace `version`, `control_root`, `bn254_control_id` and `verification_key`, then rebuild. The editing step of `docs/upgrading-groth16-verifier.md` leaves out the last one. Without it the selector is wrong: `620b4c8a`.
- Seal layout: selector (4 bytes), `a` (64), `b` (128, order `x_c1, x_c0, y_c1, y_c0`), `c` (64).
- Failure, tested in `contracts/consumer_twap/tests/submit.rs`: `verify` returns an error if the proof is wrong, and is stopped by Stellar if one of its points is not on the curve. A caller has to use `try_verify` and handle both.

## CVE-2026-32322

[GHSA-x2hw-px52-wp4m](https://github.com/advisories/GHSA-x2hw-px52-wp4m): comparing BN254 or BLS12-381 scalar values skips the modular reduction. Fixed in `soroban-sdk` 25.3.0, 23.5.3 and 22.0.11. The verifier code does not compare scalar values, so the bug probably does not reach it. We use 25.3.2 anyway.

## Tools

- Newest tags: `rs-soroban-sdk` v30.1.0, `stellar-cli` v30.1.0, `rs-stellar-xdr` v30.0.0.
- Testnet runs protocol 30. It accepts contracts built with `soroban-sdk` 25.3.2, and `stellar-cli` 30.1.0 works with it (both used in Milestone 3). We stayed on 25.x because Nethermind's verifier is written for it.
- `boundless-xyz/boundless`: archived, last push 2026-11-30.

## Stellar's ledger data (checked for Milestone 4)

- **Which validators sign.** On mainnet they sign under the quorum set of the example settings for validators in [stellar/packages](https://github.com/stellar/packages/blob/54046c5c4f9b5804924ed6b3215d452e3909fa16/docs/examples/pubnet-validator-full/stellar-core.cfg). The settings that Stellar's Go SDK brings for Captive Core list only 7 of its 10 organisations, and so have another hash.
- **What archives leave out.** A ledger without transactions has no results and no transaction set in them ([CheckpointBuilder.cpp](https://github.com/stellar/stellar-core/blob/v30.0.0/src/history/CheckpointBuilder.cpp)).
- **Reading protocol 30.** `stellar-xdr` 30.0.0 reads its ledgers.
- **RISC Zero's fast signature checks need two patches.** Its `curve25519-dalek` (tag `curve25519-4.1.3-risczero.0`) builds for the zkVM only together with its `crypto-bigint` (tag `v0.5.5-risczero.0`).

## Not checked yet

Trade extraction, Soroban AMM evidence, identical image IDs on a Mac (two x86_64 machines agree), and the seal encoding in risc0-ethereum.
