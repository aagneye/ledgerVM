# Where every milestone stands

One line of verdict for each, with the evidence behind it. A milestone is PASS only when its report shows the commands that were run and what they answered. PARTIAL means that something is left, and the report says what.

[final-project-acceptance.md](final-project-acceptance.md) sums it all up.

The test numbers are the ones of that time: later milestones run all earlier tests again.

| # | Goal | Verdict | Commits | Report |
|---|---|---|---|---|
| 0 | Audit and feasibility | PARTIAL | in several, not one range | [upstream findings](../docs/upstream-findings.md), [laptop proof test](../docs/laptop-proof.md) |
| 1 | Pinned toolchains, a tiny guest with a fixed image ID | PASS | `f54f50c` to `b5e7ef0` | [report](../docs/milestone-1.md) |
| 2 | One real Groth16 proof | PASS | `1974f7f` to `ac14ef6` | [report](../docs/milestone-2.md) |
| 3 | Verifier and consumer contract on testnet | PASS | `ac14ef6` to `124993d` | [report](../docs/milestone-3.md), [final security checks](milestone-3-security-checks.md) |
| 4 | Stellar's ledgers checked inside the guest | PASS | `124993d` to `f805a8e` | [report](../docs/milestone-4.md) |
| 5 | Trades from those ledgers, with TWAP and VWAP | PASS | `f805a8e` to `428c592`, then documents | [report](milestone-5.md) |
| 6 | A real proof of the price guest | PASS | `7d0b9eb` to `b8b532d`, then the report | [report](milestone-6.md) |
| 7 | A second consumer contract, for prices | PASS | `323889c` and `d4360a3`, then the report | [report](milestone-7.md) |
| 8 | One full run, from ledgers to a contract | PASS | `811c224` to `4a95836`, together with Milestones 7 and 9 | [report](milestone-8.md) |
| 9 | Security review, fuzzing and attack tests | PASS | `0b14b07`, `f9d9d3a`, `5bf0821`, `84e4f5e` | [report](milestone-9.md) |
| 10 | Speed, limits and recovery | PASS | none on code | [report](milestone-10.md) |
| 11 | Everything tested from scratch, then no more changes | PASS | frozen at `aa52e3d` | [report](milestone-11.md) |
| 12 | Licence, documents and submission | PASS | `baea631` to the end, documents only | [report](milestone-12.md) |

## Milestone 0

- **Built:** a check that Stellar's archive files match what validators signed, a list of upstream versions and licences, and a real Groth16 proof made on the laptop.
- **Left:** a second person's audit of the source on a Mac. It has not been pushed.
- **Security findings:** RISC Zero before 3.2.0 must not be used, and neither must verifiers with its old settings (selector `e71e6620`).

## Milestone 1

- **Built:** the tiny guest, its container build, `methods/IMAGE_ID`, `scripts/check.sh`.
- **Mandatory tests:** 10 passed, 0 failed. Two clean builds gave the same image ID.
- **Not checked:** a build on a Mac.
- **Next:** Milestone 2 followed and is done.

## Milestone 2

- **Built:** the prover, the proof file, `ledgervm verify`, two real proofs in `proofs/milestone-2`.
- **Mandatory tests:** 28 passed, 0 failed. Laptop and server gave the same image ID, and the laptop accepted the server's proof.
- **Not checked:** the proof on a Mac.
- **Security findings:** the BN254 curve and the setup key, in [proving.md](../docs/proving.md#limits).
- **Next:** Milestone 3 followed and is done.

## Milestone 3

- **Built:** Nethermind's verifier with the settings of RISC Zero 3.2.0, the consumer contract, both on testnet, and `scripts/testnet-demo.sh`.
- **Mandatory tests:** 35 passed, 0 failed, and all 256 one-bit changes of the proof refused. On testnet the real proof was accepted and the fakes were refused.
- **Security findings:** three points were checked again afterwards (byte order of a control ID, Nethermind's issue 22, `soroban-sdk` 25.3.2). All three passed. Nobody outside the project has audited the contracts.
- **Earlier milestones:** still passing.
- **Next:** Milestone 4 followed and is done.

## Milestone 4

- **Built:** `crates/stellar-auth`, `crates/stellar-archive`, a guest that checks ledgers, journal version 1.
- **Mandatory tests:** all passed, 0 failed, and all 22 attacks refused. Each of 27 checks was switched off once, and a test failed each time.
- **Left out on purpose:** a proof of this guest. The price guest makes the same checks, and that one is proved.
- **Security findings:** whom you still have to trust is in [trust-model.md](../docs/trust-model.md).
- **Earlier milestones:** still passing.
- **Next:** Milestone 5 followed and is done.

## Milestone 5

- **Built:** `crates/sdex-prices`, `crates/price-journal`, the price guest, journal version 2, and a second program that works out the same prices without any of that code.
- **Mandatory tests:** 163 passed, 0 failed, 0 skipped, in a new clone with an empty build cache. All 24 planned attacks refused inside the zkVM. 47 rules broken on purpose, each noticed by a test.
- **Blocked:** none. **Not checked:** a build on a second computer.
- **Security findings:** one tiny trade can set the TWAP of a quiet moment, and the price can be older than its end time suggests. The contract of Milestone 7 has to guard against both.
- **Earlier milestones:** still passing. Their image IDs, proofs and the deployed contract's code are unchanged.
- **Next:** Milestone 6 followed.

## Milestone 6

- **Built:** a prover that works in two steps and can be interrupted, both proofs of four testnet ledgers in `proofs/milestone-6`, and `ledgervm verify` for both kinds.
- **Mandatory tests:** 230 passed, 0 failed, 0 skipped, in one full check together with the code of Milestones 7 to 9.
- **On the Azure server:** the same four ledgers in 23 seconds on one Tesla T4, with the same result as the laptop's 24 minutes. That was on 29 December, on a rented server.
- **Not checked:** the proof on a Mac.
- **Security findings:** a review of the new code found five faults, all repaired and tested. None made a false proof pass.
- **Earlier milestones:** still passing. Their image IDs and proofs are unchanged.
- **Next:** Milestone 7 followed.

## Milestone 7

- **Built:** `contracts/price_consumer`, which keeps a price only with a valid proof and within limits set at its creation, and answers SEP-40.
- **Mandatory tests:** 59 contract tests passed, 0 failed, on Windows and on Linux. 68 rules broken on purpose, each noticed by a test. The real proof of Milestone 6 is accepted, and more than 500 changed copies are refused.
- **On testnet:** since 29 December 2026. [price-consumer.md](../docs/price-consumer.md#one-on-testnet) names it.
- **Security findings:** a valid price can be replaced by one that gets too old sooner, so prices can be held up, not falsified.
- **Earlier milestones:** still passing. Both contracts on testnet still build to the same bytes.
- **Next:** Milestone 8 followed.

## Milestone 8

- **Built:** scripts from Stellar's archive to a price in a contract, and a second real proof: twelve ledgers with ten trades.
- **Mandatory tests:** the whole way ran once with ledgers nobody chose. It was killed twice on the way and went on correctly. Every false input was refused, or changed nothing.
- **On testnet:** `demo.sh` put this proof into a contract there on 29 December 2026.
- **Security findings:** a review found faults in the scripts, all repaired. None let a wrong proof or price through.
- **Earlier milestones:** their image IDs and proofs are unchanged.
- **Next:** Milestone 9 followed.

## Milestone 9

- **Built:** tests with random input for everything that reads data, and [security.md](../docs/security.md), one page on who could attack and what stops them.
- **Mandatory tests:** 230 passed, 0 failed, 0 skipped, 12 of them random ones. 142 rules broken on purpose over all milestones, each noticed by a test.
- **Not done:** an audit by somebody outside the project.
- **Security findings:** none that lets a false price or proof through. What stays open is BN254, the setup key, the validators' keys, and prices that can be held up.
- **Earlier milestones:** still passing. Image IDs and proofs are unchanged.
- **Next:** Milestone 10 followed.

## Milestone 10

- **Measured:** up to 63 mainnet ledgers in the guest, two real proofs on the laptop, the check of a proof, what the contract uses and costs on testnet, and bad files of up to 1 GB.
- **With graphics cards:** the first proofs of mainnet prices, up to 200 ledgers in 32 minutes on one Tesla T4, with 10,175 MiB of its memory. Three cards at once proved three ranges without slowing each other.
- **On the laptop's small graphics card:** Milestone 8's twelve ledgers in 4 min 18 s instead of 42 minutes, with the same result.
- **Findings:** the proof is what takes the time. A server's graphics card makes it about 60 to 70 times faster than the laptop's processor, without a change to the code.
- **Earlier milestones:** no code changed.
- **Next:** Milestone 11 followed.

## Milestone 11

- **Frozen:** `aa52e3d` is the last commit with code. After it only documents and pictures change. The first freeze was `ff12313`, and [what came between](milestone-11.md#2-the-freeze) changed no guest and no contract on testnet.
- **Mandatory tests:** 239 passed, 0 failed, 0 skipped in Linux, and 213 in Windows. At the first freeze it was 230 and 194, both from a new clone with empty build folders.
- **Second computer:** the full check also passed on the Azure server, with empty build folders: 230 passed, 0 failed, 0 skipped.
- **On a Mac:** all tests but those of the prover and the guests, on GitHub.
- **Security findings:** nothing new.
- **Earlier milestones:** still passing. Image IDs, proofs and the contracts on testnet are unchanged.
- **Next:** Milestone 12 followed.

## Milestone 12

- **Built:** the licence, credits for the work of others, README, architecture, submission text and a picture of the demo.
- **Checked:** every claim in seven documents against the code, and every link.
- **Public:** since 29 December 2026. The README's check worked from a new copy without a login.
- **Earlier milestones:** no code changed since the freeze.
