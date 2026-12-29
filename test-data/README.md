# Real ledgers for the tests

Three runs of ledgers, and what validators signed about the one after each. Every record is copied byte for byte from the history archives of the Stellar Development Foundation, downloaded on 28 and 29 December 2026. Together they are about 500 KB.

| | `testnet/` | `testnet-6497651-6497662/` | `pubnet/` (mainnet) |
|---|---|---|---|
| Ledgers | 6473657 to 6473660 | 6497651 to 6497662 | 66220070 to 66220073 |
| Signed ledger after them | 6473661 | 6497663 | 66220074 |
| Archive | `history.stellar.org/prd/core-testnet/core_testnet_001` | the same | `history.stellar.org/prd/core-live/core_live_001` |
| Checkpoint file | `0062c7bf` | `0063257f` | `03f2703f` |
| Used for | all tests, and the proof of Milestone 6 | the proof of Milestone 8 | all tests |

| File | Holds | XDR type of a record |
|---|---|---|
| `ledger.xdr` | the headers of the ledgers | `LedgerHeaderHistoryEntry` |
| `results.xdr` | the results of their transactions | `TransactionHistoryResultEntry` |
| `transactions.xdr` | the transaction set of the signed ledger | `TransactionHistoryEntry` |
| `scp.xdr` | the validators' messages about the signed ledger | `SCPHistoryEntry` |
| `journal.json` | what the Stellar guest must publish for these ledgers; not in the second folder | |
| `prices.json` | what the price guest must publish: the average prices of XLM in USDC, and the trades behind them | |
| `horizon-trades.json` | the same trades as Stellar's Horizon server lists them, and one after them | |

`journal.json` was computed by a separate JavaScript program, not by the code it tests. So was `prices.json`, by [`scripts/check-prices.mjs`](../scripts/check-prices.mjs).

## Check that they are real

```bash
./scripts/fetch-test-data.sh
```

It downloads the twelve original files (8 MB), compares them with [`SOURCES.sha256`](SOURCES.sha256), cuts the same records out again, and compares those with [`SHA256SUMS`](SHA256SUMS).

The archives are only where the files come from. Nothing is trusted because of that: the guest checks the validators' signatures itself.

## Check the prices

```bash
node scripts/check-prices.mjs
```

It reads the trades out of `results.xdr` with its own code, asks Horizon for the same trades, compares both, and works out the averages again. It prints the exact addresses it asked. Horizon has no average like ours, so only the trades can be compared with it.

`--saved` uses `horizon-trades.json` instead of asking. That file is Horizon's answer of 28 December 2026, byte for byte. It is only compared with: the guest never sees it.

"USDC" on the test network is not one asset. In these ledgers two different issuers have one, and only the one named in `prices.json` counts.
