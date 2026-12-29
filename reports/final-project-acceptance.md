# Is LedgerVM finished?

29 December 2026. This page sums up all milestones and says what the evidence allows us to claim. Each line points to a report with the commands and their results.

## Verdict: PARTIAL

**Everything needed to use, check and submit the project works, and no known fault lets a false price or proof through.** It is not a full PASS, because one milestone has a part that was not done:

| Milestone | Missing | Why |
|---|---|---|
| 0 | A second person's audit of the source, on a Mac | Not received |

Milestones 6 and 10 were PARTIAL until 29 December. What they missed was a run on a rented server with graphics cards. [It is done now](milestone-10.md#with-graphics-cards).

## All milestones

| # | Goal | Verdict | Report |
|---|---|---|---|
| 0 | Audit and feasibility | PARTIAL | [findings](../docs/upstream-findings.md), [laptop test](../docs/laptop-proof.md) |
| 1 | Pinned toolchains, a guest with a fixed image ID | PASS | [report](../docs/milestone-1.md) |
| 2 | A real Groth16 proof | PASS | [report](../docs/milestone-2.md) |
| 3 | Verifier and first contract on testnet | PASS | [report](../docs/milestone-3.md), [security checks](milestone-3-security-checks.md) |
| 4 | Stellar's ledgers checked in the guest | PASS | [report](../docs/milestone-4.md) |
| 5 | Trades, TWAP and VWAP | PASS | [report](milestone-5.md) |
| 6 | A real proof of prices | PASS | [report](milestone-6.md) |
| 7 | The price contract | PASS | [report](milestone-7.md) |
| 8 | One run, from ledgers to a contract | PASS | [report](milestone-8.md) |
| 9 | Security review and attacks | PASS | [report](milestone-9.md) |
| 10 | Speed and limits | PASS | [report](milestone-10.md) |
| 11 | Everything from scratch, then the freeze | PASS | [report](milestone-11.md) |
| 12 | Licence, documents, submission | PASS | [report](milestone-12.md) |

## What has to be true before we call it complete

| Condition | Evidence | Met |
|---|---|---|
| Every milestone has passed | the table above | **no**, Milestone 0 is PARTIAL |
| All required functions work | [Milestone 11](milestone-11.md) | yes |
| All required tests pass | 239 in Linux and 213 in Windows, 0 failed, 0 skipped | yes |
| Earlier milestones still work | their tests are in the same run, and nothing old was changed | yes |
| Proofs checked by something else than the prover | `ledgervm`, which cannot make proofs, on two systems, and the contracts | yes |
| The contract works | on testnet and on a network of our own | yes |
| The whole way was shown | [Milestone 8](milestone-8.md#2-the-run) | yes |
| Security limits are written down | [security.md](../docs/security.md) | yes |
| Speed was measured | [Milestone 10](milestone-10.md) | yes, with and without a graphics card |
| Others can repeat it | [Milestone 11](milestone-11.md#6-the-commands-in-the-documents) | yes. The full check also passed on a [second computer](milestone-11.md#10-limitations), the server |
| Documents say what the program does | each claim compared with the code, [Milestone 12](milestone-12.md#3-how-the-texts-were-checked) | yes |
| No critical fault is open | none in this repository. BN254 and the setup key are risks we cannot repair | yes |

## The main numbers

| | |
|---|---|
| Last commit with code | `aa52e3d` |
| Tests | 239 passed, 0 failed, 0 skipped |
| Rules broken on purpose, one at a time | 142, each noticed by a test |
| Real proofs | 6 files, all `VALID`. Their SHA-256 are in [Milestone 11](milestone-11.md#5-every-proof-and-program). Four more, from graphics cards, are in [proofs/milestone-10](../proofs/milestone-10/README.md) |
| Program that proves prices | image ID `e70c5bca23e571e18a138f2b9c3b50d21af462ec499782ccf82d8e41263d0ddc` |
| Price contract on testnet | `CA2OE3AHOD3H5OYHA7Z7HMWNT74UFEUBJKWJV2SIWBDKY62LQPLREQLE` |
| Time for a proof on a laptop's processor | 24 minutes for 4 testnet ledgers, 42 minutes for 12 |
| The same 12 with that laptop's small graphics card | [4 min 18 s](milestone-10.md#on-the-laptops-own-graphics-card) |
| 4 and 12 testnet ledgers on one Tesla T4 | 23 and 35 seconds |
| 200 mainnet ledgers, 16 and a half minutes, on one Tesla T4 | 32 minutes |
| Time to check one | 0.02 s |
| What the contract uses to check one | 36 million instructions, 9% of what Stellar allows |

## Against the hackathon's four criteria

These are facts to judge by, not points we give ourselves.

- **Working product (30).** One command shows it: `./scripts/demo.sh`. It ran on Stellar's testnet as judges will run it. Weak spots: without a graphics card it is slow, and somebody has to start each proof.
- **Innovation (25).** The price is proved from the validators' signatures up to the average. We know of no other on Stellar, and we have not searched everywhere. The zkVM, the verifier and SEP-40 are the work of others.
- **Market fit (25).** Lending protocols need prices that cannot be bent in a quiet market, and $10 million was lost that way in February 2026. One graphics card proves a quarter of an hour of mainnet in about half an hour, so a price can be ready within the hour our limits allow. Nobody uses LedgerVM yet.
- **Code quality (20).** One command builds and tests everything from nothing. Every image ID and contract can be built again, byte for byte.

## What would make it a full PASS

An audit of the source by a second person, on another computer. That would close Milestone 0.

The repository has been public since 29 December 2026. A new copy, made without a login, checked the proof of Milestone 8 as the README says: `VALID`.
