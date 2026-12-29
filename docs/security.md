# Security

What could go wrong, what stops it, and what does not. **Nobody outside the project has audited LedgerVM.** The reviews named here were done inside it.

## Do not protect real money with this

Five risks stay open. None can be repaired in this repository alone.

| Risk | What it means | What would help |
|---|---|---|
| **The curve BN254** | On 6 December 2026 the Ethereum Foundation said it [should be treated as insecure](https://blog.ethereum.org/2026/12/06/bn254-security-warning), without publishing an attack. Whoever can break it can forge the proof a contract checks | Another curve, in RISC Zero's last step and in Stellar's host functions. The STARK proof does not use it, but no contract can check that one |
| **The setup key** | [L2Beat reports](https://l2beat.com/zk-catalog/risc0) that the key RISC Zero 3.2.0 uses had one contributor. If they kept their secret, they can forge proofs. We have not checked the key | A ceremony with many contributors |
| **Validators' keys** | A price is as good as the validators who signed. Leaked keys of 2 validators in each of 7 organisations are enough to invent mainnet ledgers | Move to a new contract at once. [What to do](price-consumer.md#when-the-validators-or-the-program-change) |
| **A manipulated market** | The proof shows what was traded, not that the price was fair. Whoever makes the proof also picks the ledgers | The contract's limits make it dearer, not impossible. [What they do not stop](price-consumer.md#what-it-does-not-protect-against) |
| **Code by others** | RISC Zero, Nethermind's verifier, Soroban's SDK, `stellar-xdr` and Stellar's own host functions are used as they are | Every version is fixed in a lockfile, with its hash. The known faults are below |

## Who could attack, and what stops them

| Attacker | Can | Is stopped by |
|---|---|---|
| **The archive**, or anyone between it and you | send wrong, missing or invented ledgers | The guest: signatures, hash chain, result hashes. A changed ledger gives no proof |
| **Whoever runs the prover** | choose ledgers and votes, change every input, change the program | The guest checks every input. Another program has another image ID. The ledgers, the network and the validators are in the journal. The choice of ledgers is **not** stopped, only limited |
| **Whoever passes on a proof file** | change any byte, add text that looks like a result | `ledgervm verify`: the proof, the program, the journal, the version and the setup are checked with values built into the command, and it never repeats text from a refused file. Three fields are the prover's own notes, and [proving.md](proving.md) says which |
| **Someone who invents validators** | get a valid proof about ledgers that never existed | Nothing in the proof itself. The command and the contract compare the validators' hash with one they were given |
| **Whoever sends to the contract** | send anything, in any order, again and again | The checks in [price-consumer.md](price-consumer.md#what-it-checks). A refused price changes nothing |
| **Whoever created the contract** | choose loose limits or a wrong verifier | Nothing afterwards: there is no admin. Read `config()` before you use a contract |
| **Someone who reads the price wrongly** | take an old price for a new one | `fresh_price()` and `lastprice()` stop answering when it is too old |

## What was tried

Every line is a test in this repository. They run with `scripts/check.sh`.

| Border | Tried | Where |
|---|---|---|
| Archive to guest | changed signatures, headers, results and transaction sets, missing and repeated ledgers, another network, votes under other validators, keys anyone can sign for | `crates/stellar-auth/tests`, `host/tests/stellar_guest.rs` |
| Trades to price | every kind of operation and result, failed transactions, zero and negative amounts, numbers at the limits, empty ledgers, other issuers of the same code | `crates/sdex-prices/tests`, `host/tests/price_guest.rs` |
| Input to guest | changed bytes, lengths, counts and order at random; random bytes; invented trades, compared with a second calculation | `crates/sdex-prices/tests/fuzz.rs` |
| Journal | every changed byte string is refused or means something else | `crates/price-journal/tests/fuzz.rs` |
| Proof files | every field changed, text changed at random, fake and nested receipts, another spelling of the same proof | `crates/proof-artifact/tests`, `cli/tests` |
| Real STARK proof | one bit changed in every 1,000th byte, another journal, another guest | `host/tests/price_proof.rs` |
| Real Groth16 proof, in the contract | one bit changed in each byte of the proof and of the journal | `contracts/price_consumer/tests/real_proof.rs` |
| Contract | all limits on both sides of the boundary, repeats, older prices, future ledgers, a verifier that stops or answers oddly, bad settings | `contracts/price_consumer/tests` |
| Interrupted and repeated runs | a folder of another request, a cut file, an overwritten proof | `host/tests/commands.rs` |

The random tests take about a minute by default. For a longer run, which takes a few minutes:

```bash
LEDGERVM_FUZZ_SEED=7 LEDGERVM_FUZZ_ROUNDS=60000 cargo test --release --locked \
  -p price-journal -p sdex-prices -p proof-artifact --test fuzz
```

A failure in the tests of prices and proof files names its seed and round. For the journal the seed is the one you gave, or the fixed one.

## Known faults in the libraries

All versions in all lockfiles were compared with osv.dev and with GitHub's advisories. The two critical ones of 2026 for RISC Zero ([GHSA-2hwm-f3w3-mqh4](https://github.com/risc0/risc0/security/advisories/GHSA-2hwm-f3w3-mqh4), [GHSA-g6qg-9j8p-7j87](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87)) are repaired in the version used here, and so are older ones, and CVE-2026-32322 in Soroban's SDK. The rest, none of which we found a way to reach:

| Package | Advisory | Where | Why it does not matter here |
|---|---|---|---|
| `curve25519-dalek` 4.1.4, and RISC Zero's copy of 4.1.3 | RUSTSEC-2026-0620 | guests, host, contract tests | Only in code for AVX-512, which needs a special build |
| `crypto-bigint` 0.5.5 | RUSTSEC-2026-0387, timing | guests, contract tests | There is no secret |
| `stellar-xdr` 25.0.0 | GHSA-x57h-xx53-v53w, GHSA-3xhm-p452-9wjh | contracts, build tools and tests only | Only in reading saved test snapshots, and there are none |
| `soroban-env-host` 25.2.2 | GHSA-pm4j-7r4q-ccg8, low | contract tests | Not in the compiled contract |
| `heapless` 0.7.17 and 0.8.0 | RUSTSEC-2026-0574 to 0582 | through RISC Zero and `stellar-strkey` | No use found. Not followed function by function |
| `ruzstd` 0.7.3 | RUSTSEC-2026-0344 | host | Only for reading program files, and those are ours |
| `rsa` 0.9.10 | RUSTSEC-2023-0071, timing | host, through RISC Zero's installer library | There is no private key |
| `tracing-subscriber` 0.2.25 | RUSTSEC-2025-0055 | host, guests | It writes no log here |

`atomic-polyfill`, `bincode` 1.3.3, `chrono` 0.4.46, `derivative`, `number_prefix` and `paste` have no maintainer any more. No fault is known in them.

## Reporting a fault

If you find a way to get a false price or a false proof accepted, please tell the owner of this repository in private first, not in a public issue.
