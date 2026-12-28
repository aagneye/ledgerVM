# Groth16 verifier

Checks a RISC Zero proof on Stellar. It has no admin, stores nothing and cannot be upgraded.

This is Nethermind's contract, not ours: a copy of `contracts/groth16-verifier` from [stellar-risc0-verifier](https://github.com/NethermindEth/stellar-risc0-verifier) at commit `e8ff6ea202db195352c0141ecc533ff649393fe4`, under the Apache License 2.0 (see `LICENSE`). **It has not been audited**, as its README says.

We copied it because its settings are compiled in, and upstream has those of RISC Zero 3.0.0. That verifier refuses 3.2.0's proofs, and accepts proofs from releases whose proofs can be forged.

| File | Change |
|---|---|
| `parameters.json` | RISC Zero 3.2.0's version, control root, control ID and verifying key |
| `src/test.rs` | A proof made by 3.2.0, in place of upstream's from 3.0.0 |
| everything else | none |

The verifying key has to change too, though the editing step of upstream's upgrade guide names only the other three values. With the old key the selector would be `620b4c8a`, and the contract would refuse every proof. The right selector is `2f34b762`.

`crates/proof-artifact/tests/contract_settings.rs` compares `parameters.json` with the RISC Zero release this repository uses.
