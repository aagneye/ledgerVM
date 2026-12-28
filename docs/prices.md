# How prices are worked out

The price guest (`methods/price-guest`) is given two assets and the same evidence as the Stellar guest. First it runs every check of that guest: [trust-model.md](trust-model.md) says which. Only then does it read the trades of the two assets out of the ledgers, and publish two average prices. If a check fails, or there is no price, it stops, and there is nothing to prove.

The rules are in `crates/sdex-prices`. Everything is a whole number: there is no floating point anywhere, and a number that gets too large stops the program.

## What counts as a trade

Stellar has an exchange of its own, with offers and liquidity pools. When an operation trades, the transaction's result lists what it was matched with: each offer and each pool once, with both assets and both amounts. **Each entry in such a list is one trade here.** Stellar calls it a claim atom.

The lists are in each ledger's `TransactionResultSet`, and that is all the guest needs. Its SHA-256 is in the ledger's header (`txSetResultHash`), and the header is covered by the validators' signatures. The transactions themselves are not needed, because an entry already names both assets, both amounts and the direction. `txSetHash` is something else: the hash of what was sent in, not of what came of it.

| In the results | What happens |
|---|---|
| Transaction succeeded (`txSUCCESS`) | read |
| Succeeded, and somebody else paid the fee (`txFEE_BUMP_INNER_SUCCESS`) | read once: the operations are listed only in the inner result. If the inner result says it failed, the guest stops |
| Transaction failed, with or without a fee bump | left out, even if it lists trades: none of them took effect |
| Operation failed | left out: it lists nothing |
| `ManageSellOffer`, `ManageBuyOffer`, `CreatePassiveSellOffer`, `PathPaymentStrictReceive`, `PathPaymentStrictSend` | read. These five are the only operations that can trade there |
| Entry of an offer (`CLAIM_ATOM_TYPE_ORDER_BOOK`) | a trade |
| Entry of a pool (`CLAIM_ATOM_TYPE_LIQUIDITY_POOL`) | a trade |
| Entry in the old form (`CLAIM_ATOM_TYPE_V0`) | the guest stops. Stellar has not written it since protocol 18, and only protocol 30 is accepted |
| Entry of two other assets | left out |
| Entry where one amount is zero, or both | left out: it has no price. Stellar lists two zeros when it deletes an offer that nobody can use any more. One zero is possible when a path payment ends with an amount too small to buy anything |
| Entry with an amount below zero | the guest stops. Stellar never writes one |

Every other trade counts, however small.

**Exchanges that run as contracts are not included** (Soroban AMMs such as Aquarius or Soroswap). Their trades are contract events, which the results hold only as a hash.

An asset is its type, its code and its issuer, all three. Anybody can issue another "USDC": the testnet ledgers in `test-data/` have two.

### What is known about a trade

| Field | Meaning |
|---|---|
| ledger | from its header |
| `transaction` | the transaction's place in the ledger, from 1 |
| `operation` | the operation's place in the transaction, from 1 |
| `fill` | the entry's place in the operation's list, from 0. Entries that are left out are counted too, so the numbers are the same as Horizon's |
| `base_amount`, `quote_amount` | in the assets' smallest unit, 10⁻⁷ |
| `base_sold` | whether the offer or the pool sold the base asset. Otherwise it bought it |
| time | when the ledger closed, in milliseconds (CAP-88), from its header |

## The two averages

**Base** is the asset that is priced, and **quote** is the one it is priced in. For the price of XLM in USDC, base is XLM. A price is written as a whole number with 14 decimals: 11463520069854 means 0.11463520069854.

### VWAP, weighted by volume

```text
VWAP = floor( sum of quote_amount × 10^14 / sum of base_amount )      over all trades
```

### TWAP, weighted by time

```text
price of ledger i = floor( sum of its quote_amount × 10^14 / sum of its base_amount )
TWAP              = floor( sum of price × milliseconds it held / all those milliseconds )
```

All trades of a ledger happen when it closes, so together they give one price, and their order does not matter. That price holds until the next ledger with a trade closes, or until the last ledger of the range closes.

| Situation | What happens |
|---|---|
| Ledgers before the first trade | The TWAP begins at the first ledger with a trade. There is no price before that, and filling in a later one would claim something nobody knew then. The journal says when it began |
| Ledgers without a trade after that | The last price stays |
| Trades in the last ledger | No time passes after it, so they count for the VWAP and not for the TWAP |
| One trade | Both averages are its price, if a ledger comes after it |
| No trades | refused: `NoTrades` |
| Trades in the last ledger only, or a range of one ledger | refused: `NoTime`. An average over no time means nothing |
| A ledger that does not close after the one before | refused: `BadCloseTime`. Stellar does not allow it |
| A closing time in whole seconds only, or one that disagrees with its seconds | refused: `BadCloseTime`. The first happens once, in the ledger that brought protocol 30 |
| Trades outside the range | They cannot get in: the guest reads only ledgers in the range, and their numbers are in the journal |
| A number that does not fit in 128 bits | refused: `Overflow` |

Both are rounded down. The VWAP is less than one unit of the 14th decimal below the exact value, and the TWAP less than two. So a price below 0.00000000000001 becomes 0, and the journal is still valid.

## The journal, version 2

292 bytes with no gaps, numbers big-endian. A contract gets the digest that the proof commits to by hashing these bytes with SHA-256. The code is in `crates/price-journal`, which needs nothing else and works in a contract.

| Bytes | Field | Why it is there |
|---|---|---|
| 0 to 3 | version: 2 | So that nobody reads these bytes as another format |
| 4 to 35 | `network_id` | Test money has prices too |
| 36 to 67 | `quorum_set_hash` | Whose signatures count. Without it, invented validators could sign an invented price |
| 68 to 99 | `checkpoint_id` | The hash of the last ledger. Anyone can look it up |
| 100 to 103 | `start_ledger` | Which ledgers were read |
| 104 to 107 | `end_ledger` | The last of them |
| 108 to 155 | `base` | Which asset was priced |
| 156 to 203 | `quote` | In which asset |
| 204 to 211 | `twap_start_ms` | When the TWAP begins: when the first ledger with a trade closed. No trade behind the price is older. It can be later than the first ledger |
| 212 to 219 | `twap_end_ms` | When it ends: when the last ledger closed. **Not when the last trade happened**, which can be as long ago as `twap_start_ms` |
| 220 to 223 | `trade_count` | How many trades were found. Those in the last ledger count here too, and have no part in the TWAP |
| 224 to 239 | `base_volume` | How much was traded, also with the last ledger. A large volume makes the VWAP hard to move, and says nothing about the TWAP |
| 240 to 255 | `quote_volume` | The same in the other asset |
| 256 to 271 | `twap` | |
| 272 to 287 | `vwap` | Follows from the volumes. It is here so that a contract does not have to repeat the division and its rounding |
| 288 to 291 | decimals: 14 | A price is useless without them, and wrong decimals are an expensive mistake |

An asset takes 48 bytes: its type (4 bytes: 0 for XLM, 1 for a code of up to 4 letters, 2 for up to 12), its code filled up with zeros (12 bytes), and its issuer's key (32 bytes). For XLM, all 48 are zero.

Left out on purpose:

- **The rounding rule.** It is part of version 2: always down.
- **A name for the calculation.** The program's image ID already identifies it, exactly.
- **The list of trades.** It has no fixed length. Anyone can get it from the same ledgers.

## What a contract has to check

A valid proof says that the calculation is right. It does not say that the price is useful. A contract that uses one has to compare or limit all of these:

1. The image ID, which says that this program made the journal.
2. `network_id` and `quorum_set_hash`, with values somebody approved.
3. `base` and `quote`, all 48 bytes of each. The code alone is not enough.
4. How old `twap_start_ms` is. This is the only limit the journal gives on the age of the last trade. A recent `twap_end_ms` is not enough: if nobody traded for an hour, a price from an hour ago still ends now.
5. That `twap_end_ms - twap_start_ms` is long enough.
6. That the volume is large enough. This protects the VWAP only.
7. That the TWAP and the VWAP are not far apart. Only this protects the TWAP from a tiny trade, and what it allows is how far such a trade can move it.
8. That neither price is 0.

[`contracts/price_consumer`](price-consumer.md) checks all of them.

## How somebody could still get a wrong price

- **With one tiny trade.** Every trade counts here, also the smallest. In a path payment, the payer may give an offer far more than it asked for: stellar-core leaves the limit to the payer. So somebody can pay 0.0000001 USDC for 0.0000001 XLM, a price of 1, and in a ledger without other trades that is the price until the next trade. It costs almost nothing. The VWAP hardly moves, which is why check 7 above matters. The case "the smallest trade sets the price of a quiet ledger" in the tests shows it.
- **By trading with themselves.** Nothing on Stellar shows whether two accounts belong to one person.
- **By choosing the range.** Whoever makes the proof picks the ledgers, and can try many ranges until one has a price they like. A contract has to decide which end and which length it accepts.
