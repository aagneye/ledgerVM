# Milestone 3: a contract on Stellar checks the proof

28 December 2026. Goal from the brief: Nethermind's verifier with a patched SDK, and a minimal consumer contract, on Stellar testnet. They must accept the Milestone 2 proof and reject a corrupted seal and a corrupted selector.

**Result:** done. Both contracts are on testnet. The real proof was accepted, and four fakes and a repeat were refused, each in a real transaction.

| Contract | Address on testnet | SHA-256 of its code |
|---|---|---|
| Verifier | [`CAVDVLHDAO7R2XP3THQMZ6TXKYU7WT7PWQKDKB4R36MISEYLA2WY75IM`](https://stellar.expert/explorer/testnet/contract/CAVDVLHDAO7R2XP3THQMZ6TXKYU7WT7PWQKDKB4R36MISEYLA2WY75IM) | `63170fafee02e6cded84ae8421e0c2368de8daadb93408171c3c80b0816c6e46` |
| Consumer | [`CCMTRIA73AX2V7GOZSKCAJF62FQZOBOFMSXDSV6E5UF23IDKBDKCXM5I`](https://stellar.expert/explorer/testnet/contract/CCMTRIA73AX2V7GOZSKCAJF62FQZOBOFMSXDSV6E5UF23IDKBDKCXM5I) | `4f962fcb71cb6b499ca646e1111212e69a75ce0771835d9a8465750f9ab0906d` |

| Sent to the consumer | Answer | Transaction |
|---|---|---|
| The proof with one bit changed | `InvalidProof` | [`4c4de09a…`](https://stellar.expert/explorer/testnet/tx/4c4de09a7a344d81c9d28e9e73c499cde89cc99765c43fee491b46ead3aee852) |
| The proof with two of its points swapped | `InvalidProof` | [`41597e59…`](https://stellar.expert/explorer/testnet/tx/41597e597c041ea99430048e28116643dc283045afc85eb7b3f1ec602fa6bb0a) |
| The proof with another result | `InvalidProof` | [`72d9ec81…`](https://stellar.expert/explorer/testnet/tx/72d9ec815a5dc918e6650709df03108f5bce676061a940b3a964ead85bfc9ab7) |
| The proof labelled for RISC Zero 3.1.0, selector `0xe71e6620` | `WrongSelector` | [`595b411b…`](https://stellar.expert/explorer/testnet/tx/595b411bedbda64bee1242beedbd540515a612632df6fa1731934142c60f4e64) |
| **The real proof** | **accepted** | [`dd2e4137…`](https://stellar.expert/explorer/testnet/tx/dd2e4137c4f549d2861967bc29468f52cd29cdc1800ac8009d6767011e33dbc4) |
| The same result with a second real proof | `AlreadyAccepted` | [`16d6b262…`](https://stellar.expert/explorer/testnet/tx/16d6b26212e1669be5dfc3e315164a85bda563f85dfbc9d353978706970a510d) |

The result is still only the hash of a short text. No Stellar data is involved yet.

## A. Completed work

| Files | Behaviour |
|---|---|
| `contracts/groth16-verifier` | A copy of Nethermind's contract with RISC Zero 3.2.0's settings and a proof of that release in its tests. Its [README](../contracts/groth16-verifier/README.md) lists every change |
| `contracts/consumer_twap` | `submit` records a journal once, if the seal proves that our guest produced it. `accepted_at` says when that was. `image_id` and `verifier` say what the contract trusts. Nothing can change those two after it is created |
| `crates/proof-artifact/tests/contract_settings.rs` | Compares the verifier's settings with the RISC Zero release that makes our proofs |
| `scripts/testnet-demo.sh` | Creates both contracts on testnet and sends the six transactions above |
| `contracts/Cargo.toml` | `soroban-sdk` 25.3.2 for both contracts. Two helper crates come from Nethermind's repository at a fixed commit |
| `proofs/milestone-2/second-proof.json` | A second real proof of the same run, made in Milestone 2, to test repeats |
| `docs/upstream-findings.md` | Corrected: which SDK Nethermind uses, and what its upgrade guide leaves out |

How `submit` decides, in this order:

1. The seal starts with `0x2f34b762`. Otherwise: `WrongSelector`.
2. The journal is not on record. Otherwise: `AlreadyAccepted`. The record's name is SHA-256(image ID, journal). It does not depend on the seal, because anyone can turn a valid seal into another valid one.
3. The contract hashes the journal itself and asks the verifier. Only a clean "yes" counts. The verifier returns an error for some bad proofs and is stopped by Stellar for others, and both become `InvalidProof`.
4. It records the ledger number and publishes an event with the journal.

## B. Verification evidence

### What a check costs

Measured by the network. The first three rows are the most that any of the six transactions used.

| | Used | Limit for one transaction |
|---|---|---|
| CPU instructions | 33,576,459 | 400,000,000 |
| Memory | 2,728,659 bytes | 41,943,040 bytes |
| Size of the transaction | 832 bytes | 132,096 bytes |
| Fee, accepted proof | 0.0098 XLM | |
| Fee, refused fakes | 0.0014 XLM | |

### Tests

| Check | Result |
|---|---|
| `cargo test --locked` in `contracts/`, on the Windows laptop | 18 tests passed: 14 for the consumer, 4 for the verifier |
| `cargo test -p proof-artifact -p ledgervm` on the laptop | 17 tests passed |
| One bit changed in each of the proof's 256 bytes, one at a time | all 256 refused |
| `cargo clippy` on the consumer with warnings as errors, `cargo fmt --check` | passed |
| `scripts/testnet-demo.sh` from a new clone of this repository, with a new key | all six answers as expected, in 3 minutes 19 seconds |
| The code on testnet, compared with that build | the same SHA-256 for both contracts |

Do the tests notice mistakes? The consumer's first 11 tests were run against a contract that checks nothing: 9 failed, and the other two test the verifier and the platform. Then the finished contract was broken in 11 ways, one at a time, and at least one test failed each time:

- no selector check, or no check for repeats
- a returned error, a stopped verifier, or an unexpected answer taken as a yes
- the digest of the wrong bytes
- a record named after the journal only
- records in storage that expires, in `submit` or everywhere
- a record lifetime that is missing, or too short

The settings test also failed as it should with Nethermind's original settings, and with those settings upgraded without the verifying key.

## C. Incomplete work

- **The consumer cannot check the Stellar network or the validators behind a result.** The journal does not name them yet. That comes with Milestone 4.
- It records that a journal was accepted. It does not store a price yet, despite the name `consumer_twap`.
- `scripts/testnet-demo.sh` has run on Windows only, in Git Bash. It has not run on a Mac or on Linux.
- `scripts/check.sh` needs Docker, which the laptop does not have. Its contract steps were run there one by one. The guest has not changed since Milestone 2.
- Whether another operating system builds byte-identical contracts has not been checked.
- No automated checks run on GitHub.

## D. Security assessment

- **Not for real money.** The curve these proofs use should be treated as insecure, and the setup key reportedly had one contributor. See [proving.md](proving.md#limits).
- **Nothing here has been audited:** not Nethermind's verifier, and not our consumer. We have not looked for an audit of `soroban-sdk`.
- **Nobody has a key to these contracts.** There is no admin, no upgrade and no pause, so a mistake can only be fixed with new contracts. Besides its constructor, which runs once, the consumer has only `submit`, `accepted_at`, `image_id` and `verifier`. We left out Nethermind's router, timelock and emergency stop, because each needs a key holder.
- **CVE-2026-32322** is fixed in `soroban-sdk` 25.3.2. The verifier does not use the faulty comparison either.
- **Fakes cost only their sender.** A refused submission pays its own fee, stores nothing, and does not get in the way of the real one.
- **Copying somebody's proof gains nothing.** Whoever sends it first, the same result is recorded, without a name. The slower sender gets `AlreadyAccepted`, so a contract that builds on this one should ask `accepted_at`, not count on its own submission going through.
- **The consumer trusts the verifier address it was created with.** Before you rely on another copy, read its `verifier` and `image_id`, and compare the verifier's code with the hash above.
- **Records are archived, not deleted.** After 30 days a record leaves live storage. Stellar restores it before the contract can read it, so a repeat is still refused.
- The test key is a throwaway, holds only test money, and is not in this repository.

## E. Reproduction

Run everything again with your own copy of the contracts. This needs [Rust](https://rustup.rs) and the [Stellar CLI](https://developers.stellar.org/docs/tools/cli) (30.1.0 was used), and creates its own throwaway test key:

```bash
./scripts/testnet-demo.sh
```

Ask our consumer whether it has the result on record. Nothing is sent, and no key is needed:

```bash
stellar contract invoke --network testnet --send no \
  --source-account GBUDB3KSGOWHBFJJ55CY7U7AOSGWFYIBO6XUNLSX6SLHQQFTVVVBLUAK \
  --id CCMTRIA73AX2V7GOZSKCAJF62FQZOBOFMSXDSV6E5UF23IDKBDKCXM5I \
  -- accepted_at --journal f52cc8e63cf31d642b1af538324c317eefc91cd492c0624c393ddae7cbc3cf56
```

It answers with the ledger number, 6483528.

Run the tests:

```bash
cargo test -p proof-artifact      # the settings
cd contracts && cargo test        # both contracts
```

On Windows with Rust's GNU toolchain, which the laptop has, the second command stops with `export ordinal too large`. Setting `RUSTFLAGS="-C link-arg=-Wl,--exclude-all-symbols"` first avoids that.

Stellar wipes testnet a few times a year. Its [documentation](https://developers.stellar.org/docs/networks) says no more wipes are planned for 2026 and that dates are announced two weeks ahead. After one, run the script again for new contracts.

Stellar also archives test contracts that nobody extends, by default after 7 days. We extended these two to about 180 days.

## F. Next milestone

**Milestone 4:** the guest checks real Stellar ledger data: the chain of ledger headers, the validators' signatures, and the results of each ledger's transactions.

- **Needs:** ledger data from Stellar's public archives, and x86_64 Linux with Docker to build the guest. A real proof of it will probably need the GPU server again.
- **Main risks:** checking many signatures may make the proof slow, and the list of trusted validators becomes something users have to agree with. Stellar's current headers also need a newer parser than the one `soroban-sdk` 25 brings.
- **New contracts:** a new guest has a new image ID, so the consumer must be created again. The verifier can stay.
- **Size:** larger than this milestone. It is mostly new guest code and tests against changed data.
