# Real ledgers for the tests

Four ledgers of each network, and what validators signed about the one after them. Every record is copied byte for byte from the history archives of the Stellar Development Foundation, downloaded on 28 December 2026. Together they are about 360 KB.

| | `testnet/` | `pubnet/` (mainnet) |
|---|---|---|
| Ledgers | 6473657 to 6473660 | 66220070 to 66220073 |
| Signed ledger after them | 6473661 | 66220074 |
| Archive | `history.stellar.org/prd/core-testnet/core_testnet_001` | `history.stellar.org/prd/core-live/core_live_001` |
| Checkpoint file | `0062c7bf` | `03f2703f` |

| File | Holds | XDR type of a record |
|---|---|---|
| `ledger.xdr` | the headers of the four ledgers | `LedgerHeaderHistoryEntry` |
| `results.xdr` | the results of their transactions | `TransactionHistoryResultEntry` |
| `transactions.xdr` | the transaction set of the signed ledger | `TransactionHistoryEntry` |
| `scp.xdr` | the validators' messages about the signed ledger | `SCPHistoryEntry` |
| `journal.json` | what the guest must publish for these ledgers | |

`journal.json` was computed by a separate JavaScript program, not by the code it tests.

## Check that they are real

```bash
./scripts/fetch-test-data.sh
```

It downloads the eight original files (7 MB), compares them with [`SOURCES.sha256`](SOURCES.sha256), cuts the same records out again, and compares those with [`SHA256SUMS`](SHA256SUMS).

The archives are only where the files come from. Nothing is trusted because of that: the guest checks the validators' signatures itself.
