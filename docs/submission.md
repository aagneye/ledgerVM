# LedgerVM, for the judges

## In one sentence

A price on Stellar that proves itself: which ledgers it came from, that the validators signed them, and how much was traded.

## The problem

Lending contracts need prices, and today they take them from an oracle that they have to believe. On 22 February 2026 a pool on Stellar [lost about $10 million](https://blocksec.com/blog/yieldblox-dao-incident-on-stellar-oracle-misconfiguration-enabled-a-10m-drain). Somebody had moved the price in a market with almost no trading, and the oracle passed it on. The code of the lending protocol was not at fault.

## What we built

1. A program takes ledgers from Stellar's public archive and checks the validators' signatures, the chain and the results. Then it works out two averages of a pair: by time and by volume.
2. It runs in RISC Zero's zkVM, so the result comes with a proof.
3. A Soroban contract checks the proof and keeps the price. It refuses one that is too old, from too short a time, from too little trading, or whose two averages are too far apart.
4. Other contracts read it through SEP-40, the interface they already use.

Nobody has to trust us. We have no key in it, the contract has no admin, and anyone can make the next proof.

## Why now

- Protocol 25 (X-Ray) gave contracts what they need to check such proofs, in 2026.
- RISC Zero 3.2.0 came out on 15 December 2026 and repaired a fault that allowed forged proofs. The published verifier for Stellar still had the older settings when we looked, on 27 December. Ours has the new ones.
- The loss in February showed what a price without its volume can do.

## See it

```bash
./scripts/demo.sh
```

A real proof goes into a new contract on testnet. Five changed copies are refused first, in trial runs that leave no transaction. The same proof is refused a second time, and by a second contract that asks for ten times as much trading. It uses only free test money, and takes five to ten minutes the first time, and about one minute after that.

## What you can verify

| Question | Evidence |
|---|---|
| **Does it work?** (30) | The command above. Real proofs in [`proofs`](../proofs), which `ledgervm verify` checks on your computer. Contracts and transactions in the [README](../README.md#on-stellar). [The full test run](../reports/milestone-11.md) |
| **Is it new?** (25) | We know of no other price on Stellar that is proved from the validators' signatures. It joins proofs in contracts, which are new in 2026, with two things Stellar already had: its own exchange and SEP-40 |
| **Who needs it?** (25) | Lending protocols and anyone who settles against a price. It fits the interface they use. It is not ready for real money, and [security.md](security.md) says why |
| **Can others build on it?** (20) | The ledger checks are a library of their own. 142 rules were broken on purpose, one at a time. Eight went unnoticed at first and got a test, and now [a test notices each](../reports/milestone-9.md). [architecture.md](architecture.md) has the reasons behind each decision |

## What is not finished

- **Speed.** Twelve ledgers are one minute of testnet. Our laptop needed 42 minutes to prove them on its processor, and [4 minutes with its small graphics card](../reports/milestone-10.md#on-the-laptops-own-graphics-card). One Tesla T4, a server card from 2018, needed 35 seconds. A quarter of an hour of mainnet took it 32 minutes, so [two or three such cards](../reports/milestone-10.md#with-graphics-cards) would keep up with the ledgers, by our estimate.
- **No service.** Somebody has to start each proof.
- **No audit.** And the curve that Soroban uses for such proofs, BN254, should be treated as insecure, says the Ethereum Foundation since 6 December 2026. Do not protect real money with this.
- **Only Stellar's own exchange.** Trades on exchanges that run as contracts are not seen.

## The work

All of it was made during the hackathon, from 27 to 29 December 2026. The commits show the order, and [every milestone](../reports/milestone-status.md) has its own report. The work of others is in [THIRD_PARTY.md](../THIRD_PARTY.md).
