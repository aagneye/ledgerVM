# The contract that keeps a price

`contracts/price_consumer` is a Soroban contract that stores the latest average price of one asset in another. It takes a new price only with a proof that the price guest worked it out, and only if the price keeps every limit that was set when the contract was created.

There is no admin, no upgrade and no way to change a setting. [prices.md](prices.md) says how the prices are worked out, and [trust-model.md](trust-model.md) who you trust.

**State:** written, tested, and [on Stellar's testnet](#one-on-testnet). It is not on mainnet. The tests run the real verifier on [the real proof of Milestone 6](../proofs/milestone-6/testnet-6473657-6473660/proof.json): it is accepted once, and refused with any byte changed. To try the limits one by one, other tests use a stand-in for the verifier.

## What it checks

Anyone may call `submit(seal, journal)`. The checks run in this order, and the first one that fails gives the answer. Nothing is stored before all of them have passed.

| Check | Why | If not |
|---|---|---|
| The seal begins with `2f34b762` | It names RISC Zero 3.2.0's verifier. Release 3.1.0, `e71e6620`, accepts forged proofs | `WrongSelector` |
| The journal has 292 bytes, version 2 and 14 decimals | So that nobody reads other bytes as a price | `WrongLength`, `WrongVersion`, `WrongDecimals` |
| `network_id` is the one in the settings | Test money has prices too | `WrongNetwork` |
| `quorum_set_hash` is the one in the settings | Anyone can invent validators and have them sign invented prices | `WrongQuorumSet` |
| `base` and `quote` are the ones in the settings, all 48 bytes | Anyone can issue another "USDC" | `WrongBase`, `WrongQuote` |
| Neither price is 0 | A price below 0.00000000000001 is rounded down to 0, and somebody may divide by it | `ZeroPrice` |
| Both prices fit in an `i128` | SEP-40's prices are of that type | `PriceTooLarge` |
| The TWAP ends after it begins | An average over no time means nothing | `NoTime` |
| It does not end later than now | Ledgers from the future are forged | `InFuture` |
| It began at most `max_age_ms` ago | The last trade can be as old as the start, and the journal does not say. A recent end is not enough | `TooOld` |
| It covers at least `min_duration_ms` | A short average is easy to move | `TooShort` |
| `base_volume` is at least `min_base_volume` | Makes the VWAP hard to move. It does nothing for the TWAP | `VolumeTooSmall` |
| The TWAP is within `max_deviation_bps` of the VWAP | One tiny trade can set the TWAP of a quiet moment, for almost nothing. Only this limits it | `TooFarApart` |
| It is not the journal on record | | `AlreadyAccepted` |
| `end_ledger` is later than the one on record | A proof stays valid for ever. Without this, anyone could put an older price back | `NotNewer` |
| The verifier confirms the proof, for `image_id` and the SHA-256 of the journal | Everything above is only a claim until then. It is last because it costs the most | `InvalidProof` |

The distance between the averages is measured against the VWAP: `|TWAP - VWAP|` may be at most `VWAP × max_deviation_bps / 10000`, rounded down.

A contract sees the time in whole seconds. So a price can be up to one second older than `max_age_ms` before the contract notices.

After an accepted price, the contract stores it, publishes the event `accepted` with the journal's digest and the price, and keeps itself and the price in live storage for at least 30 more days. After that Stellar archives them, and restores them when somebody needs them.

## Error codes

| Code | Name | From |
|---|---|---|
| 1 | `WrongSelector` | `submit` |
| 2 | `InvalidProof` | `submit`. Also if the verifier stops, gives an unknown answer, or does not exist |
| 3 | `AlreadyAccepted` | `submit` |
| 4 | `WrongLength` | `submit` |
| 5 | `WrongVersion` | `submit` |
| 6 | `WrongDecimals` | `submit` |
| 7 | `WrongNetwork` | `submit`, and `base` on another network than the one in the settings |
| 8 | `WrongQuorumSet` | `submit` |
| 9 | `WrongBase` | `submit` |
| 10 | `WrongQuote` | `submit` |
| 11 | `ZeroPrice` | `submit` |
| 12 | `PriceTooLarge` | `submit` |
| 13 | `NoTime` | `submit` |
| 14 | `InFuture` | `submit` |
| 15 | `TooOld` | `submit`, `fresh_price` |
| 16 | `TooShort` | `submit` |
| 17 | `VolumeTooSmall` | `submit` |
| 18 | `TooFarApart` | `submit` |
| 19 | `NotNewer` | `submit` |
| 20 | `NoPrice` | `fresh_price` |
| 21 | `ZeroHash` | creation: `image_id`, `network_id` or `quorum_set_hash` is only zeros |
| 22 | `NotAnAsset` | creation: `base` or `quote` is not how a journal writes an asset |
| 23 | `SameAsset` | creation: `base` and `quote` are the same |
| 24 | `BadMaxAge` | creation: `max_age_ms` is 0 |
| 25 | `BadMinDuration` | creation: `min_duration_ms` is 0, or longer than `max_age_ms` |
| 26 | `BadMinVolume` | creation: `min_base_volume` is 0 |
| 27 | `BadMaxDeviation` | creation: `max_deviation_bps` is over 1000, which is 10% |

The first three have the same numbers as in `consumer_twap`. When a contract cannot be created, Stellar reports a general error, and the code is only in the diagnostic events.

## Settings

They are given once, as one `Config`. These are our suggestions for the price of XLM in Circle's USDC on mainnet:

| Setting | Value | Why |
|---|---|---|
| `verifier` | your own copy of `contracts/groth16-verifier` | Whoever can change the verifier can make up prices. This one has no admin |
| `image_id` | `methods/price-guest/IMAGE_ID` | Build the guest yourself and compare |
| `network_id` | `7ac33997544e3175d266bd022439b22cdb16508c01163f26e5cb2a3e1045a979` | SHA-256 of mainnet's passphrase |
| `quorum_set_hash` | `040355b75766e6799d1ef69ce03f114530a06d922dd64b5e885da907a453841d` | Look at the validators in [`quorum-sets/pubnet.json`](../quorum-sets/pubnet.json) first, and check that they still sign under this hash |
| `base` | 48 zero bytes | XLM |
| `quote` | `000000015553444300000000000000003b9911380efe988ba0a8900eb1cfe44f366f7dbe946bed077240f7f624df15c5` | USDC, with Circle's issuer |
| `max_age_ms` | 3600000, 1 hour | Has to cover the average itself, the time to prove it, and the time until the next price. Shorter is safer |
| `min_duration_ms` | 900000, 15 minutes | About 180 ledgers. A wrong price counts only for the time until the next trade, so the longer the average, the less it moves |
| `min_base_volume` | 50000000000, which is 5,000 XLM | 702 of 800 quarter hours had more |
| `max_deviation_bps` | 100, which is 1% | In 677 of 800 quarter hours the highest and the lowest price were closer than that, so the averages were too |

The 800 quarter hours are those from 20 December 2026, 09:00 UTC, to 28 December, 17:00 UTC, from Horizon's trade statistics. That is eight days of one market. Look at your own pair before you choose.

**One hour is too short without a good graphics card.** The laptop's processor needed 24 minutes for four testnet ledgers, and a quarter of an hour of mainnet is about 180 much fuller ones. With the laptop's small card they would take about 2 hours, by our estimate. One Tesla T4 was just fast enough. It proved 200 mainnet ledgers in 32 minutes, and a contract with an hour and 15 minutes as its limits took that price 53 minutes after the average had begun: [the run](../reports/milestone-10.md#with-graphics-cards). `min_base_volume` had to be lower than here, because that quarter of an hour was a quiet one. For a price that is always there, let several cards take turns, or use a faster one. If a proof takes too long, raise `max_age_ms`, and do not shorten the average to save time.

What a limit costs: if it is too strict, prices are refused and the last one gets too old. Then `fresh_price()` and `lastprice()` stop answering. For a lending contract that is better than a wrong price, but it has to be ready for it.

The contract refuses some settings that switch a check off, such as a `min_base_volume` of 0, but not all that are too loose. It accepts a `max_age_ms` of a hundred years, and a `min_base_volume` of 1. A `min_duration_ms` as long as `max_age_ms` is accepted too, and then no price can arrive in time.

## Reading the price

### With its own functions

| Function | Answer |
|---|---|
| `fresh_price()` | The price, or the error `NoPrice` or `TooOld`. **Use this one, or `lastprice`** |
| `latest()` | The last accepted price, however old it is. For showing it, not for deciding anything |
| `config()` | All settings |

A `Price` has `twap` and `vwap` with 14 decimals (11463520069854 is 0.11463520069854), `start_ms` and `end_ms`, `start_ledger` and `end_ledger`, `trade_count`, `base_volume` and `quote_volume` in 10⁻⁷, `checkpoint_id`, `journal_digest`, and `accepted_at`, the ledger in which this contract accepted it.

### From your own contract

[`contracts/example_lending`](../contracts/example_lending/src/lib.rs) is a small contract to copy. It asks this one what XLM is worth, and says how much somebody may borrow. Its tests run it against this contract, the real verifier and a real proof. The core of it:

```rust
let oracle = PriceFeedClient::new(&env, &oracle);
let last = oracle.lastprice(&Asset::Stellar(collateral));
let price = last.ok_or(Error::NoPrice)?.price; // too old, or none yet: do not lend
let value = amount * price / 10i128.pow(oracle.decimals());
```

- Copy [`sep40.rs`](../contracts/example_lending/src/sep40.rs) into your project. It needs nothing but `soroban-sdk`.
- **Do not add the crate `price-consumer` to your contract.** Its functions would become functions of your contract too.
- **Be ready for no price**, and keep a way to change the oracle's address: [why](#when-the-validators-or-the-program-change).
- Check that the oracle prices the right pair the right way round, as the example does.

To check a proof file in a Rust program, use `Artifact::verify` from [`crates/proof-artifact`](../crates/proof-artifact). That alone does not make a price true: compare the journal's network and validators too, as [`cli/src/prices.rs`](../cli/src/prices.rs) does.

### With SEP-40

[SEP-40](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0040.md) is Stellar's standard interface for price oracles. A contract that reads prices this way can call it without new code. Check two things first: how old a price it accepts, and whether it can be pointed to another oracle later. This contract prices one pair, so a reader with many assets needs one contract for each, and something that joins them. No lending contract has read from it yet.

| Function | Answer |
|---|---|
| `base()` | The asset prices are given in. **SEP-40 calls it the base, and the journal calls it the quote.** For XLM in USDC this is USDC |
| `assets()` | The one asset that is priced: XLM |
| `decimals()` | 14 |
| `resolution()` | `min_duration_ms` in seconds, rounded up: the shortest time a price covers. New prices do not come at fixed times |
| `lastprice(asset)` | The TWAP, or nothing once it is too old |
| `price(asset, timestamp)` | The same, if `timestamp` is in the time that the TWAP covers |
| `prices(asset, records)` | A list with that one price, if `records` is not 0. Older ones are not kept |

- **`timestamp` is when the TWAP began**, in seconds, not when it ended. A reader who checks the age itself then never takes a price for younger than it is. With the settings above it is always at least 15 minutes ago, so a reader that wants prices from the last 10 minutes refuses them all.
- Assets are named by the address of their Stellar Asset Contract. On another network than the one in the settings, the same asset has another address. There `assets()` is empty, the three price functions give nothing, and `base()` stops with `WrongNetwork`, because SEP-40 leaves it no way to answer "none". `fresh_price()` still works.

## When the validators or the program change

The contract cannot follow. That is on purpose: whoever could change the settings could also make up prices.

What happens by itself:

1. Journals from the new validators are refused with `WrongQuorumSet`, and proofs of a new guest with `InvalidProof`.
2. No new price arrives, and the last one gets older than `max_age_ms`.
3. `fresh_price()` answers `TooOld`, and `lastprice()` nothing.

What somebody has to do:

1. **Validators:** find out who they are now and whether you trust them. [trust-model.md](trust-model.md#when-something-changes) says what to look at. Work out the hash of the new quorum set.
   **Program:** read what changed, build the guest, and compare the image ID.
2. Create a new contract with the new value. The others can stay.
3. Submit a price to it, and read it back.
4. Point every contract that reads the old one to the new address. SEP-40 expects an oracle to keep its address, and this one does not. So a contract that reads it needs a way to change the address, and whoever holds that key is trusted.

**If validators' keys leak, do not wait for the last price to get too old.** Whoever has enough of them can get invented prices accepted by the old contract, and nobody can switch it off. Move the readers at once.

## What it does not protect against

- **Choosing the ledgers.** Whoever makes the proof picks the range, and can try many until one suits them. The limits make the choice smaller, not harmless.
- **Trading with oneself.** It cannot be told from real trading, and it counts for the volume.
- **A small push.** One tiny trade can still move the TWAP by as much as `max_deviation_bps` allows.
- **A newer price that began earlier.** Only the end has to be later. So somebody can replace a price with one that starts longer ago and gets too old sooner, and `fresh_price()` stops answering. Proofs being made at that moment are lost too, if their ledgers end earlier. The next price repairs it, but it can be done again and again, for one proof each time. Prices can be held up this way, not falsified. Asking for a later start instead would be worse: whoever proves the shortest averages could then shut out everybody else.
- **Nobody submitting.** The contract does nothing by itself. Somebody has to make proofs and send them.
- **Trades on exchanges that run as contracts.** The price guest does not see them.

Nobody outside the project has audited it.

## Creating one

`scripts/price-on-stellar.sh` creates the verifier and this contract, offers it five changed copies of a proof, then the real one, and reads the price back. It needs Rust and the [Stellar CLI](https://developers.stellar.org/docs/tools/cli). [end-to-end.md](end-to-end.md) shows the whole way there and lists every setting.

```bash
stellar container start local     # a Stellar network of your own, in Docker
./scripts/price-on-stellar.sh local testnet native \
  USDC:GCZC3VUBR5SJSBTC5LNOBCL6YXEHORPVN3NWYT4MSBTJJ25VYM2X66YU \
  proofs/milestone-6/testnet-6473657-6473660/proof.json
```

With `testnet` as the first word it does the same on Stellar's public test network. **Its limits are far too loose for real use**, so that a saved proof still passes in years. The table above has better ones, and end-to-end.md says how to set them.

The settings that say whom the contract trusts come from this repository and not from the proof:

```bash
cargo run --release --locked -p ledgervm -- settings pubnet native \
  USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN
```

The script builds the contracts with `stellar contract build`. That leaves the path of your folder out of the files, so its hashes differ from those of `cargo build`, but they are the same in every folder.

Compare `config` with what you meant before anyone reads a price from it: nothing can be corrected later.

## One on testnet

Created by `scripts/demo.sh` on 29 December 2026, with its loose limits: a `max_age_ms` of ten years, so `fresh_price()` will go on giving this old price. It holds the price of [Milestone 8's proof](../proofs/milestone-8/testnet-6497651-6497662).

| | |
|---|---|
| The price contract | [`CA2OE3AHOD3H5OYHA7Z7HMWNT74UFEUBJKWJV2SIWBDKY62LQPLREQLE`](https://stellar.expert/explorer/testnet/contract/CA2OE3AHOD3H5OYHA7Z7HMWNT74UFEUBJKWJV2SIWBDKY62LQPLREQLE) |
| Its verifier | [`CACIYXDY3GE5LRLNF3YF2BUCZLNSU2H3XE4PMZCEKVJLAZFKZ6LOP6GU`](https://stellar.expert/explorer/testnet/contract/CACIYXDY3GE5LRLNF3YF2BUCZLNSU2H3XE4PMZCEKVJLAZFKZ6LOP6GU) |
| The proof accepted | [`950797e5…`](https://stellar.expert/explorer/testnet/tx/950797e5241f3e5be4d0e3d5d3abab9a27f02e4e19d763811b32c505aeff4b5d), ledger 6498792 |
| SHA-256 of the contract's code, on testnet and from `stellar contract build` | `d19796ba1b1bcfd8b556c66e2929d574053779c51df7f982590531d1e94c9b62` |
| SHA-256 of the verifier's code, the same way | `cc4354b414abb1fcbb67d0493d428ea736293095f4df3675173915855532c1b6` |

Reading it costs nothing and needs no account with money in it:

```bash
stellar contract invoke --network testnet --source-account GAEURHED7FEGI62RO2V4J6GCL2B2U6BBEGL4A2G2BP62M2UZMUSZN6B6 \
  --id CA2OE3AHOD3H5OYHA7Z7HMWNT74UFEUBJKWJV2SIWBDKY62LQPLREQLE --send no -- fresh_price
```

An older one, created an hour earlier with the same code, holds the price of Milestone 6's proof: [`CALNNMIL…`](https://stellar.expert/explorer/testnet/contract/CALNNMIL6XTGIKDFLE2CUNQV2YYOS3KHHUPESZ6WSE4GBDMFOSKAA6VO).

## What it costs

On testnet the first price cost 8.83 XLM, and all but 0.002 of that was rent for the next 30 days, nearly all of it for the contract's code. Contracts with the same code share it: the first price in the second one cost 0.10 XLM. Checking the proof is cheap. [Milestone 10](../reports/milestone-10.md#7-what-the-contract-uses) has the numbers.
