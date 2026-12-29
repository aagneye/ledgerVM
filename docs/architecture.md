# How LedgerVM is built

For somebody who wants to change it, or build on it. [trust-model.md](trust-model.md) says whom you have to trust, and [security.md](security.md) what can go wrong.

## The idea

A Soroban contract cannot read old ledgers, and it cannot check thousands of trades: that costs too much. So the work is done outside, by anybody. A zkVM proves that a known program did it, and the contract checks only the proof. The program checks its own input against the validators' signatures. That way nobody in between has to be trusted.

```mermaid
flowchart TD
  A[History archive] -->|ledgers| B[Host]
  B -->|the same bytes| C[Price guest in the zkVM]
  C -->|journal, 292 bytes| D[Prover]
  D -->|STARK, then Groth16| E[Proof file]
  E --> F[ledgervm verify]
  E --> G[Price contract]
  G -->|seal, image ID, digest| H[Groth16 verifier]
  G -->|fresh_price, SEP-40| I[Lending contract]
```

Only two of these decide something: the **guest** and the **price contract**, with its verifier. The archive, the host, the prover and whoever sends the proof can all lie. Then there is no proof, or the contract refuses it. What they can still do is choose which ledgers to prove, within the contract's limits.

## The parts

| Part | What it does | What it must never do |
|---|---|---|
| `crates/stellar-auth` | Checks signatures, the hash chain and the results of ledgers | Trust anything the host says |
| `crates/sdex-prices` | Takes the trades of one pair out of checked results, and works out TWAP and VWAP with whole numbers only | Read results that `stellar-auth` has not checked |
| `crates/ledger-vm-core` | The journal that `stellar-auth` gives, and what the first guest reads. All three guests contain it | Change without new image IDs |
| `crates/price-journal` | The 292 bytes a proof commits to. The guest writes them and the contract reads them with this same code | Depend on anything else, so that both can use it |
| `methods/price-guest` | Joins the three above in the zkVM. Its image ID is in `methods/price-guest/IMAGE_ID` | Change without a new image ID |
| `crates/stellar-archive`, `host` | Reads archive files, runs the guest, makes proofs | Decide whether anything is true |
| `crates/proof-artifact`, `cli` | The proof file, and the command that checks one | Trust a value from the file. The image ID and the setup are built in |
| `contracts/groth16-verifier` | Nethermind's verifier, with RISC Zero 3.2.0's settings | |
| `contracts/price_consumer` | Keeps the last price that has a proof and is within its limits | Have an admin |
| `contracts/example_lending` | An example to copy: reads such a price through SEP-40 | Be used with real money as it is |

There are two older parts. `methods/guest` with `contracts/consumer_twap` was the first test of a proof on Stellar, and that contract is on testnet. `methods/stellar-guest` checks ledgers without working out prices. Both stay, so that everything recorded about them can still be checked.

## One price, step by step

1. `scripts/fetch-ledgers.sh` downloads a range of ledgers and the one after it, whose votes confirm the range.
2. The host puts them into one file, `input.bin`. Before that, and again before proving, it runs the guest without a proof, so bad ledgers fail in seconds and not after half an hour.
3. The guest checks everything and writes the journal: network, validators, range, times, assets, trades, volumes, TWAP, VWAP.
4. The prover makes a STARK proof (`stark.json`) and turns it into a Groth16 proof (`proof.json`), which is small enough for a contract. Both are checked before they are saved.
5. Somebody sends the seal (260 bytes) and the journal (292 bytes) to the price contract.
6. The contract compares the journal with its settings and limits, which is cheap. Then it asks the verifier. Only then does it store the price.
7. Another contract calls `fresh_price()`, or `lastprice()` from SEP-40.

## Decisions, and why

| Decision | Why | What it costs |
|---|---|---|
| Check validators' signatures in the guest | Otherwise a proof only says that the sums are right, for any numbers | In short ranges the signatures take most of the cycles |
| The quorum set is in the journal, not in the program | Validators change. Then only the contract is replaced, not the program | Whoever uses a proof has to compare it |
| Whole numbers only, rounded down once per division | Everybody gets the same digits | A price is less than 0.00000000000002 too low |
| TWAP and VWAP together | Next to real trading, a tiny trade can move the TWAP but hardly the VWAP. If it is the only trade it sets both, so the contract also asks for a minimum volume | Two numbers to explain |
| No admin in the contract | Whoever can change a setting can make up prices | A change needs a new contract and a new address |
| Guests are built in a pinned container | Everybody gets the same image ID | A download of 1.7 GB |
| The proof is made in two steps, and both are saved | The second step can be repeated without the first | Two files |

## What it is not

- Not a price feed that runs by itself. Somebody has to make each proof and send it.
- Not fast on a laptop: [milestone 10](../reports/milestone-10.md) has the times.
- Not a full check of Stellar's consensus protocol.
- Not for exchanges that run as contracts (Soroban AMMs).

## Adding another calculation

The checks on the ledgers do not know about prices, so another program can use them. [`count_transactions.rs`](../crates/stellar-archive/examples/count_transactions.rs) is a small one that runs. This is its core:

```rust
// First check everything. Until this line, all of `input` may be a lie.
let checked = stellar_auth::check(input)?;
// Then read the same bytes again. Now they are Stellar's.
let evidence = Evidence::decode(input)?;
```

- **Always call `check` first, on the same bytes.** Checked and unchecked ledgers have the same type, so the compiler does not notice if you forget it. `check_chain` and `check_consensus` are only halves of it: neither is enough alone.
- **Publish `checked` with your result.** It holds the network and the hash of the quorum set. Whoever reads the result has to compare both with ones they trust: [why](trust-model.md#what-you-have-to-check).

For a proof on Stellar, it then needs:

1. A guest of its own in `methods`, like `methods/price-guest`: a `main` that reads the input, calls your function and commits the journal. List it in `methods/Cargo.toml` and `methods/build.rs`, and add it to `Guest` in `host/src/prover.rs`.
2. A journal with a fixed layout, like `crates/price-journal`, that the guest writes and the contract reads.
3. A contract that knows the image ID, the network and the quorum set, like `contracts/price_consumer`. Do not start from `contracts/consumer_twap`: it does not look at who signed.

Nobody has gone all the way with another calculation yet.
