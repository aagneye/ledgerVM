# LedgerVM

[![check](https://github.com/aagneye/ledgerVM/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/aagneye/ledgerVM/actions/workflows/check.yml)

**Prices on Stellar that come with a proof.** LedgerVM reads ledgers from Stellar's public archive, checks that the validators signed them, and works out the average price of a pair on Stellar's own exchange. All of that runs inside a zkVM, a virtual machine that can prove what a program did. A Soroban contract checks that proof and keeps the price. It trusts no price server, and no key of ours.

**[Try to fake a price in your browser](https://ledgervm.vercel.app/).** The page takes a real proof of a mainnet price and asks our verifier on Stellar's testnet, live. The proved price is accepted, and any other is refused. It needs no wallet. Its code is one file on the [gh-pages branch](https://github.com/aagneye/ledgerVM/tree/gh-pages), and [GitHub Pages](https://aagneye.github.io/ledgerVM/) has a second copy.

**For** lending protocols, and any contract that needs a price. One contract keeps the price of one pair. It answers [SEP-40](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0040.md), Stellar's standard interface for oracles.

**Already in use.** [LedgerLend](https://ledgerlend.vercel.app), a lending app on Stellar testnet, values collateral with a price proven by LedgerVM.

**Why now.** In February 2026 a lending pool on Stellar [lost about $10 million](https://blocksec.com/blog/yieldblox-dao-incident-on-stellar-oracle-misconfiguration-enabled-a-10m-drain): somebody moved the price of a market with almost no trading, and the price oracle passed it on. Here the volume, the length of the average and the ledgers are part of what is proved, and the contract refuses a price from a market that was too quiet, for too short a time, or too uneven. The limit on volume is meant for exactly that case. We have not replayed February's ledgers: the program reads only those of protocol 30. Contracts can check such proofs since Protocol 25 (X-Ray), which came in the same year.

> **Do not protect real money with this yet.** Nobody outside the project has audited it. The Ethereum Foundation says that the curve behind these proofs, BN254, should be treated as insecure, and the setup key of RISC Zero 3.2.0 is reported to come from one contributor. The STARK proof depends on neither and is saved too, but no contract can check it. [docs/security.md](docs/security.md) lists every open risk.

## How to run

You need [Rust](https://rustup.rs), the [Stellar CLI](https://developers.stellar.org/docs/tools/cli) 30.1.0 and a bash shell. No Docker, no account, no environment variables.

```bash
./scripts/demo.sh
```

It uses only free test money, and takes five to ten minutes the first time, because it compiles everything, and about one minute after that. It checks a real proof on your computer, creates a price contract on Stellar's testnet, and offers it five changed copies of the proof, in trial runs that leave no transaction. The contract refuses each of them. Then it takes the real one and refuses it a second time. A second contract, which asks for ten times as much trading, refuses even the real one. At the end you see the price:

![The output of demo.sh on testnet: five changed proofs refused, the real one accepted, and the price](docs/demo.svg)

The proof in the demo is of twelve testnet ledgers from 29 December 2026, with ten trades of XLM for Circle's test USDC. Money on testnet is free, so the price itself means nothing. The demo's contract has very loose limits so that it can be repeated in years. [Better ones](docs/price-consumer.md#settings) would refuse this price as too old.

**Only want to check the proof?** This needs only [Rust](https://rustup.rs) and an internet connection:

```bash
cargo run --release --locked -p ledgervm -- verify proofs/milestone-8/testnet-6497651-6497662/proof.json
```

It prints `VALID` and the price. Change any digit of the seal or the journal, and it prints `REFUSED` with the reason.

**Want to make a proof yourself?** [docs/end-to-end.md](docs/end-to-end.md) goes from Stellar's newest ledgers to a price in a contract, in four commands. That needs x86_64 Linux or WSL2, Docker and 16 GB of memory.

## On Stellar

| On testnet | |
|---|---|
| **The price contract**, with the price of [Milestone 8's proof](proofs/milestone-8/testnet-6497651-6497662) in it | [`CA2OE3AHOD3H5OYHA7Z7HMWNT74UFEUBJKWJV2SIWBDKY62LQPLREQLE`](https://stellar.expert/explorer/testnet/contract/CA2OE3AHOD3H5OYHA7Z7HMWNT74UFEUBJKWJV2SIWBDKY62LQPLREQLE) |
| The proof it accepted | [`950797e5…`](https://stellar.expert/explorer/testnet/tx/950797e5241f3e5be4d0e3d5d3abab9a27f02e4e19d763811b32c505aeff4b5d) |
| Its verifier | [`CACIYXDY3GE5LRLNF3YF2BUCZLNSU2H3XE4PMZCEKVJLAZFKZ6LOP6GU`](https://stellar.expert/explorer/testnet/contract/CACIYXDY3GE5LRLNF3YF2BUCZLNSU2H3XE4PMZCEKVJLAZFKZ6LOP6GU) |
| The verifier, from Milestone 3 | [`CAVDVLHDAO7R2XP3THQMZ6TXKYU7WT7PWQKDKB4R36MISEYLA2WY75IM`](https://stellar.expert/explorer/testnet/contract/CAVDVLHDAO7R2XP3THQMZ6TXKYU7WT7PWQKDKB4R36MISEYLA2WY75IM) |
| Our first contract, which records proved results | [`CCMTRIA73AX2V7GOZSKCAJF62FQZOBOFMSXDSV6E5UF23IDKBDKCXM5I`](https://stellar.expert/explorer/testnet/contract/CCMTRIA73AX2V7GOZSKCAJF62FQZOBOFMSXDSV6E5UF23IDKBDKCXM5I) |
| A real proof, accepted there. It is of our first test program, which only hashes a text, not of a price | [`dd2e4137…`](https://stellar.expert/explorer/testnet/tx/dd2e4137c4f549d2861967bc29468f52cd29cdc1800ac8009d6767011e33dbc4) |
| The same proof with one bit changed, refused | [`4c4de09a…`](https://stellar.expert/explorer/testnet/tx/4c4de09a7a344d81c9d28e9e73c499cde89cc99765c43fee491b46ead3aee852) |
| The same proof claiming another result, refused | [`72d9ec81…`](https://stellar.expert/explorer/testnet/tx/72d9ec815a5dc918e6650709df03108f5bce676061a940b3a964ead85bfc9ab7) |

## How it works

```mermaid
flowchart TD
  A[Stellar's archive] -->|ledgers, not trusted| B[Guest in the zkVM]
  B -->|checks signatures, chain and results,<br/>then works out the averages| C[Proof]
  C --> D[Price contract]
  D -->|only with a valid proof,<br/>within its limits| E[Lending contract]
```

- **Real ledgers only.** The guest checks the validators' signatures, the hash chain and the results of every ledger. Changed ledgers give no proof. Somebody can invent validators and have them sign invented ledgers, but the proof names its validators, and the contract refuses all but the ones it was created with. [Whom you still have to trust](docs/trust-model.md)
- **Two averages.** The TWAP counts how long each price lasted, the VWAP how much was traded at it. One tiny trade can bend the first but hardly the second, so the contract refuses a price when they are too far apart. [The rules](docs/prices.md)
- **Nobody can change the contract.** It has no admin. Every limit is set when it is created, and anyone can read them. [All checks](docs/price-consumer.md)
- [Architecture](docs/architecture.md), for the parts and the reasons behind them

## What is finished, and what is not

| Works, with a real proof or a real run | Not there |
|---|---|
| Trades of Stellar's own exchange, from testnet and mainnet ledgers | Exchanges that run as contracts (Soroban AMMs) |
| Real proofs of prices: of testnet on a laptop, and [of mainnet on a graphics card](proofs/milestone-10/README.md) | A mainnet price in a contract on Stellar's own networks. So far a contract on a network of our own took it |
| A contract that refuses everything we tried but the real proof | An audit, and use with real money |
| One run from the newest ledgers to a contract | A service that does this all day. Somebody has to start each proof |
| A quarter of an hour of mainnet, proved in 32 minutes [on one graphics card from 2018](reports/milestone-10.md#with-graphics-cards) | That speed on a laptop. Twelve testnet ledgers, one minute, took ours [4 minutes with its small graphics card](reports/milestone-10.md#on-the-laptops-own-graphics-card) and 42 without. A quarter of an hour of mainnet would take that card about 2 hours, by our estimate |

Every milestone has a report with its commands, results and open points: [the status of all twelve](reports/milestone-status.md).

## Use it in your project

| You want to | Start with |
|---|---|
| Read a price in your contract | [`contracts/example_lending`](contracts/example_lending/src/lib.rs), about 100 lines to copy. It needs only SEP-40, and [this page](docs/price-consumer.md#from-your-own-contract) says what to look out for |
| Have a price contract for your own pair and limits | [Creating one](docs/price-consumer.md#creating-one), and [which limits](docs/price-consumer.md#settings) |
| Check proof files in a Rust program | [`crates/proof-artifact`](crates/proof-artifact), and the comparison in [`cli/src/prices.rs`](cli/src/prices.rs) |
| Prove something else about Stellar's ledgers | [`count_transactions.rs`](crates/stellar-archive/examples/count_transactions.rs), and [the steps](docs/architecture.md#adding-another-calculation) |

## Run the checks

**Without Docker,** on Linux or a Mac. This runs all tests but those of the prover and the guests:

```bash
cargo test --locked
(cd contracts && cargo test --locked)
```

On Windows with Rust's GNU toolchain, set `RUSTFLAGS="-C link-arg=-Wl,--exclude-all-symbols"` for the second one.

**Everything,** on Ubuntu 24.04, x86_64 (WSL2 works), with about 20 GB of free disk:

```bash
./scripts/setup-linux.sh   # once; asks for sudo to install packages
./scripts/check.sh
```

It builds the guests again in their pinned container, compares their image IDs with the ones in this repository, and runs every test. The first run downloads 1.7 GB. See [docs/guest-build.md](docs/guest-build.md). GitHub runs [both](https://github.com/aagneye/ledgerVM/actions/workflows/check.yml) after every change.

A second program works out the same prices without any of this code, and compares the trades with Stellar's public server. It needs only [Node.js](https://nodejs.org). `check.sh` runs it too, and says so if Node.js is missing:

```bash
node scripts/check-prices.mjs
```

## Where things are

| Folder | What it holds |
|---|---|
| `contracts` | `price_consumer`, the price contract: **start reading here**. `example_lending`, a contract that reads its price. `groth16-verifier`, Nethermind's proof checker with RISC Zero 3.2.0's settings. `consumer_twap`, our first contract, which is [not for prices](contracts/consumer_twap/README.md) |
| `crates` | `stellar-auth` checks ledgers. `sdex-prices` works out prices. `price-journal` is what a proof says. `stellar-archive` reads archive files. `proof-artifact` is the proof file. `ledger-vm-core` has the journal of the ledger checks |
| `methods` | The three programs that run in the zkVM, each with its `IMAGE_ID`. `price-guest` is the one in use, and the other two are earlier steps |
| `host`, `cli` | The prover, and `ledgervm`, which checks proofs and cannot make any |
| `proofs` | Real proofs |
| `test-data`, `quorum-sets` | Twenty real ledgers, and the validators that testnet and mainnet rely on |
| `docs`, `reports` | How it works, and what was checked |
| `scripts` | The commands above. `testnet-demo.sh` and `prove.sh` belong to the first contract and the first guest |
| `experiments` | The first proof test, from before the first milestone. Some tests still read its result |

## Licence

[Apache-2.0](LICENSE). [THIRD_PARTY.md](THIRD_PARTY.md) names the work of others that is in here, most of all RISC Zero, and Nethermind's Groth16 verifier for Soroban.
