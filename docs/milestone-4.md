# Milestone 4: the guest checks real Stellar ledgers

28 December 2026. Goal from the brief: the chain of ledger headers, a scoped trust model for Stellar's consensus, and `txSetResultHash`, all checked inside the guest on small real archive files.

**Result:** done, as a run in the zkVM without a proof. A new guest takes real ledgers of testnet and mainnet, checks how they follow each other, their transaction results and the validators' signatures, and publishes a 108-byte journal. It refused all 22 attacks we tried on real data, each for the expected reason.

| | Testnet | Mainnet |
|---|---|---|
| Ledgers | 6473657 to 6473660 | 66220070 to 66220073 |
| Validators' votes in the input | 2 | 14 |
| Size of the input | 32,408 bytes | 321,976 bytes |
| Cycles in the zkVM | 2,059,005 | 14,450,909 |
| Hash of the last ledger | `b5912b23cf643f9d73e14092c55635d0b41ae8f376dfee4da885779d6c15203c` | `d0456c61594371b99e8c653deda06fd00b5741b7ffa13a848b5582420b8254a7` |
| Journal digest | `01b223507b327da14c26cee9510cacd5e6e8ba5f9ea6c7d67d6977619f2753d9` | `6a3a2ebae88f1a52777e1463afc1d3f93191608ad96897dcf2c16e45a46f60bf` |

**Whoever uses such a journal still has to decide which validators to trust.** [trust-model.md](trust-model.md) says what is checked, what is not, and what is left to them. This is not a full check of the Stellar Consensus Protocol.

Nothing was sent to Stellar, and the contracts are unchanged.

## A. Completed work

| Files | Behaviour |
|---|---|
| `crates/stellar-auth` | Every check, in plain Rust, so it runs in the guest and anywhere else with the same answer. Reads Stellar's data with Stellar's own XDR library. The one exception is the parent's hash at the start of a transaction set |
| `methods/stellar-guest` | The guest: reads the input, runs those checks and publishes the journal. If one fails, it stops with the reason, and there is nothing to prove |
| `crates/ledger-vm-core` | The journal, version 1: which bytes mean what, writing it and reading it |
| `crates/stellar-archive` | Makes the guest's input from archive files, with just enough votes. Nothing in it has to be trusted |
| `quorum-sets/` | The validators of testnet and mainnet, from the settings that the Stellar Development Foundation publishes |
| `test-data/`, `scripts/fetch-test-data.sh` | Eight real ledgers, and a script that downloads the originals and compares |
| `host` | Runs the new guest and tests it. It cannot prove it yet |
| `contracts/consumer_twap/tests/submit.rs` | New test: the contract gives a journal the same digest as the programs outside Stellar |
| `scripts/setup-linux.sh` | Fixed: in WSL it took Docker Desktop's stub for a real Docker and did not install one |

How the guest decides, in this order:

1. The input has the one format allowed, with nothing missing or left over, and names testnet or mainnet.
2. Every header is from protocol 30, has the hash of the one before it, and has the next number.
3. The SHA-256 of each ledger's results is the `txSetResultHash` in its header.
4. The quorum set is one that Stellar Core would accept.
5. Every vote is final, about the next ledger, by a validator in the quorum set who names that same quorum set, for one value, with a valid signature. No validator counts twice.
6. The votes satisfy the quorum set.
7. The transaction set is the one they voted for, and it was built on the last ledger.

## B. Verification evidence

### Attacks on real ledgers

Each was tried on the testnet ledgers inside the zkVM, and outside it on both networks. All were refused off-chain: the guest stops, so there is no proof to send. The test is `refuses_every_attack_on_real_evidence`, and the last column is what the guest itself reported.

| What was changed | Refused with |
|---|---|
| One bit of a result | `WrongResults(6473658)` |
| The results of a ledger, left out | `WrongResults(6473659)` |
| Results with the ledger number the archive puts in front | `WrongResults(6473657)` |
| A header | `BrokenChain(6473659)` |
| A ledger in the middle, left out | `BrokenChain(6473659)` |
| Two ledgers, swapped | `BrokenChain(6473659)` |
| The last ledger, left out | `WrongSlot` |
| All ledgers, left out | `NoLedgers` |
| A result, and every later header to match | `WrongCheckpoint` |
| That, and the transaction set to match | `WrongTransactionSet` |
| That, and the votes to match, but nobody signed them again | `BadSignature` |
| A signature | `BadSignature` |
| One vote, left out | `NoQuorum` |
| All votes, left out | `NoQuorum` |
| One vote, used twice | `VotesOutOfOrder` |
| The quorum set, so that one vote is enough | `OtherQuorumSet` |
| One byte of the quorum set | `OtherQuorumSet` |
| One byte of the network ID | `UnknownNetwork` |
| The network ID, to pass the ledgers off as the other network's | `BadSignature` |
| One byte of the transaction set | `WrongTransactionSet` |
| One byte too many | `TrailingBytes` |
| One byte too few | `Truncated` |

Real validators cannot be made to sign something wrong. So the rules about what they sign are tested with invented ones, in `crates/stellar-auth/tests/consensus.rs`: votes about another ledger, for different values, not final, by strangers, under different quorum sets, and on another network.

### Tests

All of these passed with `./scripts/check.sh`, in a fresh copy of the repository on the Windows laptop (WSL2, Ubuntu 24.04):

| Tests | Passed | What they show |
|---|---|---|
| `crates/stellar-auth` | 37 | Every rule, on headers and validators invented for the purpose |
| `crates/stellar-archive` | 9 | The real ledgers of both networks pass. Every attack above is refused, and so is the testnet input with any one of its 32,408 bytes changed |
| `crates/ledger-vm-core` | 10 | The journal's bytes and digest |
| `host/tests/stellar_guest.rs` | 5 | The same inside the zkVM: the journals, the refusals and the documented image ID |
| `contracts/consumer_twap` | 17 | One is new: the contract gives these journals the documented digests |

**Would the tests notice a mistake?** We switched off the guest's checks one at a time, 27 in all. At first, nothing noticed when two of them were off: the limit of 1,000 validators, and the strict signature check. Both have a test now, so for each of the 27 there is a test that fails without it.

**Beyond the eight ledgers.** We also ran the checks, outside the zkVM, on the whole archive files these ledgers come from: 64 ledgers of each network. Every one but the last passes alone, and so does every range that begins with the first. The last one cannot be checked, because the votes about the ledger after it are in the next file.

### What it costs in the zkVM

Measured with the guest on the ledgers above, by changing one thing at a time:

| | Cycles |
|---|---|
| One more vote | about 950,000 |
| One more testnet ledger, with 3 KB of results on average | about 14,000 |
| One more mainnet ledger, with 52 KB of results on average | about 180,000 |

So the signatures are 92% of the mainnet run, and a longer range needs no more of them. How long a proof of this takes has not been measured.

## C. Incomplete work

- **No proof of this guest has been made.** It ran in the zkVM's executor, which counts cycles and shows the journal but proves nothing. The real proof comes with Milestone 6.
- **No contract accepts its journals yet.** One that does must compare `network_id` and `quorum_set_hash` with values it was given, and refuse a range that is too old for its purpose. The consumer on testnet does neither, so it must not be created with this guest's image ID.
- No trades or prices are read from the results yet. That is Milestone 5.
- It accepts only protocol 30 and only one kind of signed value. And the archives leave out the transaction set of a ledger without transactions, so the signed ledger needs some. [trust-model.md](trust-model.md#when-something-changes) says what to do in these cases.
- No Mac has run any of it.

## D. Security assessment

- **What everything rests on:** the validators behind `quorum_set_hash` are honest, and whoever uses a journal approved that hash. Anyone can invent validators and get a valid proof about ledgers that never existed. A test does this up to the journal, and shows that only the hash gives them away.
- **Not a full check of the Stellar Consensus Protocol.** The guest checks final votes, not how the validators got there.
- **Old keys stay dangerous.** Whoever has enough keys of an old quorum set can sign ledgers that never existed, with any number and date. Users have to drop old hashes.
- **Three of the guest's libraries are RISC Zero's own versions**, which use the zkVM's circuits for hashing and curve arithmetic: `sha2`, `crypto-bigint` and `curve25519-dalek`. They are pinned by commit. We have not audited them.
- **[RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html)** is about `curve25519-dalek` 4.1, which we use. It affects only one backend for x86_64 processors with AVX-512, which needs a nightly compiler. The guest does not run on x86_64, and we build everything else with stable Rust.
- **Signatures are checked strictly.** Keys and signatures of small order, which can be valid for any message, are refused.
- Nothing here has been audited by anyone else.

## E. Reproduction

The rules, on any computer with [rustup](https://rustup.rs), without Docker:

```bash
cargo test -p ledger-vm-core -p stellar-auth -p stellar-archive
```

Where the test data comes from (downloads 7 MB):

```bash
./scripts/fetch-test-data.sh
```

The guest itself, on Ubuntu 24.04 (x86_64 or WSL2) with Docker. The last command prints the cycle counts:

```bash
./scripts/setup-linux.sh
cargo test -p ledger-vm-host --test stellar_guest -- --nocapture
```

## F. Next milestone

**Milestone 5:** read trades from the authenticated results, and compute a time-weighted and a volume-weighted average price from them, always the same way.

- **Needs:** nothing new. The mainnet ledgers in `test-data/` already hold five trades between XLM and USDC.
- **Main risks:** trades appear in several kinds of operation, and each kind has to be read correctly. Prices need exact rules for rounding, for very large numbers, and for a range without trades.
- **Changes:** the journal gets a price, so its version goes to 2 and the guest gets a new image ID.
