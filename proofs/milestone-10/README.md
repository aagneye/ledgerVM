# A proof of a mainnet price

Made on 29 December 2026 on one Tesla T4 in 32 minutes, from ledgers 66246071 to 66246270 of Stellar's mainnet. It says what one XLM was worth in Circle's USDC, on average over 15 minutes and 25 seconds:

| | |
|---|---|
| By time (TWAP) | 0.11193278704452 |
| By volume (VWAP) | 0.11194669996176 |
| Trades | 69, with 1,262.5657134 XLM |

To check it on your own computer, run this in the folder of the repository:

```bash
cargo run --release --locked -p ledgervm -- verify proofs/milestone-10/pubnet-66246071-66246270/proof.json
```

The first line of the answer is `VALID`. Change one digit of `seal` or `journal` in the file, and it is refused.

The folder `laptop-testnet-6497651-6497662` holds another proof, of the twelve testnet ledgers of Milestone 8, made with [a laptop's small graphics card](../../reports/milestone-10.md#on-the-laptops-own-graphics-card).

`stark.json` next to each is the proof from before the last step. The files of the mainnet proof list all four cards of the server, and it used one of them. The other runs are in [Milestone 10](../../reports/milestone-10.md#with-graphics-cards).
