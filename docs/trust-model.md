# Who you trust when you use a LedgerVM proof

A proof of the Stellar guest (`methods/stellar-guest`) says:

> Ledgers *start* to *end* follow each other on this network, and enough validators to satisfy this quorum set signed the next ledger, which is built on *end*.

It does not say that the quorum set is a good one. **Whoever uses a proof has to decide which validators to trust.** Everything else in that sentence is checked.

The price guest (`methods/price-guest`) makes the same checks first, with the same code, so all of this holds for it too. What its prices mean, and what they do not, is in [prices.md](prices.md).

## How ledgers get their authority

No validator signs a ledger header. For each new ledger they sign a value that commits to a set of transactions, and that set commits to the hash of the ledger before it. So the guest looks one ledger ahead:

```text
validators' signatures on ledger N+1
  → the transaction set of N+1        SHA-256 of its XDR is in the signed value
    → the header of ledger N          its hash is in the transaction set
      → the headers before it         each has the hash of the one before
        → each ledger's results       their hash, txSetResultHash, is in its header
```

## What the guest checks

| Question | Checked? | How |
|---|---|---|
| Do the headers form a chain? | yes | Each has the SHA-256 of the one before it, and the next number |
| Did the validators sign? | yes | Ed25519 over the network ID, the message type and the statement |
| Are they enough? | yes | They satisfy every threshold in the quorum set. Each of them names this same quorum set in its vote, so they are a quorum by their own rules too. The quorum set must be one that Stellar Core would accept. Signatures are not just counted: see [below](#why-fourteen-signatures-are-not-always-enough) |
| Did they vote for the same thing? | yes | Only final votes (`EXTERNALIZE`) count: for the right ledger, all for one value. The host has to give them sorted by the validator's key, one from each, or the guest answers `VotesOutOfOrder` |
| Did they check the transactions themselves? | **no** | Stellar Core sends a final vote only after it has. The guest cannot see which software a validator runs |
| Was consensus reached properly? | **no** | The guest does not see the earlier rounds of voting, or whether other validators agreed on something else. **This is not a full check of the Stellar Consensus Protocol** |
| Are these validators honest? | **no** | This is the assumption everything rests on |
| Are the results the real ones? | yes | SHA-256 of the XDR `TransactionResultSet` equals the header's `txSetResultHash`. The archive's records have a ledger number in front, and hashing those as they are does not give the right hash |

To make a false mainnet ledger pass under the quorum set below, somebody needs the signing keys of 2 validators in each of 7 organisations.

## What you have to check

A journal names its network and its quorum set by hash. Compare both with values you approved. Anyone can invent validators, have them sign a ledger that never existed, and get a valid proof of it. That proof has another `quorum_set_hash`, and nothing else gives it away. A test does this up to the journal, without a proof (`shows_who_signed_when_the_validators_are_invented`).

[`contracts/price_consumer`](price-consumer.md) compares both with values fixed when it is created. The older `contracts/consumer_twap` does not. It accepts only the small guest from Milestone 1, and must not be created with the image ID of the Stellar guest or the price guest: it would record their journals without looking at who signed.

## The quorum sets in this repository

They come from the example settings that the Stellar Development Foundation publishes for people who run a validator. The archives show that validators sign under exactly these: in the 64 ledgers we looked at on each network, every validator listed here signed every ledger.

| | Testnet | Mainnet |
|---|---|---|
| File | [`quorum-sets/testnet.json`](../quorum-sets/testnet.json) | [`quorum-sets/pubnet.json`](../quorum-sets/pubnet.json) |
| Needs | 2 of 3 validators, all run by the foundation | 7 of 10 organisations, and 2 of 3 validators in each |
| Source | [stellar-core v30.0.0](https://github.com/stellar/stellar-core/blob/v30.0.0/docs/stellar-core_testnet.cfg) | [stellar/packages at 54046c5](https://github.com/stellar/packages/blob/54046c5c4f9b5804924ed6b3215d452e3909fa16/docs/examples/pubnet-validator-full/stellar-core.cfg) |
| `quorum_set_hash` | `59d361aef699a1ca165dfcea7ebdedf8f9889c35cf76b35cfcb173cd72a2d669` | `040355b75766e6799d1ef69ce03f114530a06d922dd64b5e885da907a453841d` |
| Seen in ledgers | 6473600 to 6473663 | 66220032 to 66220095 |

The ten organisations on mainnet, by the domain each one uses: lobstr.co, moneygram.com, publicnode.org, stellar.blockdaemon.com, stellar.creit.tech, stellar.validator.range.org, stellar.withobsrvr.com, www.franklintempleton.com, www.stellar.org and www.ylds.com.

### Why fourteen signatures are not always enough

Mainnet's quorum set has two levels. An organisation counts when 2 of its 3 validators sign, and 7 of the 10 organisations have to count. So 14 signatures are the fewest that can be enough, but only two each from seven organisations. The test data has the real votes of all 30 validators, and `crates/stellar-archive/tests/quorum.rs` tries them:

| Validators who sign, per organisation | Signatures | Enough? |
|---|---|---|
| 2 2 2 2 2 2 2 0 0 0 | 14 | yes |
| 2 2 2 2 2 2 1 1 1 1 | 16 | no: six organisations |
| 3 3 3 3 3 3 0 0 0 0 | 18 | no: six organisations |
| 3 3 3 3 3 3 1 1 1 1 | 22 | no: still six |

Both thresholds follow from the foundation's settings: Stellar Core works them out from the list of organisations (`generateQuorumSet` in its `Config.cpp`), as a majority of an organisation's validators and as more than two thirds of the organisations. The result is confirmed by the validators themselves. Each vote names the hash of the voter's own quorum set, all 30 name the hash in the table above, and the archive holds the quorum set with that hash. It is the same as ours.

## When something changes

- **Who picks the checkpoint?** Whoever runs the host picks the ledgers. The checkpoint is the hash of the last one, and it counts only because of the signatures. We do not hand out checkpoints.
- **Validators change their quorum set.** The new one has a new hash. Do not accept a proof that names it until you have looked at it and approved it.
- **They change it one by one.** The guest refuses votes under different quorum sets. While too few validators share one, no ledger can be used as the last one. Nothing is lost: a later range can start before the change and end after it.
- **An old quorum set has to go.** Take its hash off your list. This matters even if nobody cheated: old keys can leak, and whoever has enough of them can sign ledgers that never existed, with any number and date.
- **A proof gets old.** It stays true, but it says nothing about later ledgers. If that matters, require `end_ledger` to be recent. This does not help against leaked keys, because a forger picks the ledger number.
- **Stellar gets a new protocol version.** The guest accepts only protocol 30 and refuses the rest. A new version means a look at what changed, a new guest and a new image ID.
- **The signed ledger has no transactions.** Then the archives leave out its transaction set, which the guest needs. Protocol 30 also lets validators agree on a ledger without such a set (`EMPTY_TX_SET_MS`), and the guest refuses that, because we have not seen a real one to test with. In both cases the range can end one ledger later instead.
- **Testnet is wiped.** This happens a few times a year, and the new testnet has the same passphrase. One ledger number can then have two histories, both properly signed. Mainnet does not have this problem.

## The journal of the Stellar guest, version 1

108 bytes, with no gaps. Numbers are big-endian. A contract hashes these bytes with SHA-256 to get the journal digest that the proof commits to.

| Bytes | Field | Meaning |
|---|---|---|
| 0 to 3 | version | 1 |
| 4 to 35 | `network_id` | SHA-256 of the network's passphrase |
| 36 to 67 | `quorum_set_hash` | SHA-256 of the XDR `SCPQuorumSet`, the hash validators sign |
| 68 to 99 | `checkpoint_id` | the hash of ledger `end_ledger` |
| 100 to 103 | `start_ledger` | the first ledger |
| 104 to 107 | `end_ledger` | the last ledger, included |

There is no separate label for the format: the image ID says which program wrote it, and the version says how. An empty range cannot be written, because the guest refuses it.

The price guest writes [version 2](prices.md#the-journal-version-2), which goes on after these fields.
