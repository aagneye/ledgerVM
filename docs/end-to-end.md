# From Stellar's ledgers to a price in a contract

The whole way, in four commands. Each step can be run again, and each checks what it gets from the one before.

| Step | Command | Where it runs | What it needs |
|---|---|---|---|
| 1. Get the ledgers | `scripts/fetch-ledgers.sh` | any computer with a bash shell | Rust, curl, gunzip, internet |
| 2. Prove the price | `scripts/prove-prices.sh` | x86_64 Linux, or WSL2 | the tools from `scripts/setup-linux.sh`, Docker, 16 GB of memory, 20 GB of disk |
| 3. Check the proof | `ledgervm verify` | any computer | Rust |
| 4. Put it in a contract | `scripts/price-on-stellar.sh` | any computer with a bash shell | Rust, [Stellar CLI](https://developers.stellar.org/docs/tools/cli) 30.1.0, and Docker for a network of your own |

```
history archive ──1──> ledgers ──2──> stark.json ──> proof.json ──3──> VALID
 (not trusted)                 guest checks the validators'  │
                               signatures and works out      └──4──> verifier ──> price contract ──> price
                               the prices
```

## Run it

This uses testnet's newest ledgers. Nothing is sent to a public network: the contract goes to a Stellar network on your own computer.

```bash
usdc=USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5   # Circle's test USDC, traded every minute or so

./scripts/fetch-ledgers.sh testnet latest 12 run/ledgers
# It prints which ledgers it got. Use them here:
LEDGERVM_SEGMENT_PO2=19 ./scripts/prove-prices.sh testnet run/ledgers <first> <last> native $usdc run

stellar container start local   # then wait about a minute, until this says it is healthy:
stellar network health --network local
./scripts/price-on-stellar.sh local testnet native $usdc run/proof.json
```

To skip the proof, run `./scripts/demo.sh local`. It uses a finished one. Without `local`, it does the same on Stellar's testnet.

If nobody traded the pair in those ledgers, step 2 stops before proving with `NoTrades`. Twelve testnet ledgers are one minute, so that happens now and then. Take more ledgers, or newer ones.

## If something goes wrong

| What happened | What to do | What you see |
|---|---|---|
| Step 1 stopped | Run it again. It writes each file only when it is complete | |
| Step 2 stopped while proving | Run the same command again. The STARK proof starts from the beginning, because RISC Zero keeps nothing in between | no `stark.json` yet |
| Step 2 stopped after `stark.json` | Run the same command again. Only the last step is done | `going on from .../stark.json` |
| Step 2 with other ledgers in the same folder | Use another folder | `asks for something else: use another folder` |
| Step 2 when `proof.json` is there | Nothing: it is finished | `a proof is never overwritten` |
| The archive sent wrong or changed ledgers | Fetch them again | the guest's reason, for example `BadSignature`, before any proving |
| Too little memory | Set `LEDGERVM_SEGMENT_PO2` to 19, or 18 | the prover is killed |
| Step 2 is too slow | Use an NVIDIA graphics card. [One with 4 GB](proving.md#a-small-card) made it about ten times faster | |
| Step 4 stopped | Run it again. It creates new contracts each time | what the Stellar CLI reported |
| The contract refuses the price | Look up the number in [price-consumer.md](price-consumer.md#error-codes) | `Error(Contract, #15)` is `TooOld` |

A refused price changes nothing in the contract: the last one stays until it is too old.

## All settings

No setting changes what a proof or a contract accepts, except the four limits of a new contract.

| Variable | Used by | Meaning | If not set |
|---|---|---|---|
| `LEDGERVM_SEGMENT_PO2` | `prove-prices.sh` | Size of the pieces a run is proved in, as a power of two. Each step down needs half the memory | 20 |
| `LEDGERVM_MAX_AGE_MS` | `price-on-stellar.sh` | New contract: how long ago the average may have begun | 10 years, **not for real use** |
| `LEDGERVM_MIN_DURATION_MS` | `price-on-stellar.sh` | New contract: how long the average must be | 10000 |
| `LEDGERVM_MIN_BASE_VOLUME` | `price-on-stellar.sh` | New contract: how much must have been traded, in 0.0000001 | 1 |
| `LEDGERVM_MAX_DEVIATION_BPS` | `price-on-stellar.sh` | New contract: how far TWAP and VWAP may be apart, in 0.01% | 100 |
| `STELLAR_ACCOUNT` | `price-on-stellar.sh` | The key that pays, by its name in the Stellar CLI | `ledgervm-demo`, created if missing |
| `CARGO_TARGET_DIR` | all | Where Rust puts what it builds | `target`, and `contracts/target` for the contracts |
| `RUST_LOG`, `RISC0_INFO` | `run-prices.sh` | How much RISC Zero reports about a run | set by the script |

The scripts set `STELLAR_RPC_URL` and `STELLAR_NETWORK_PASSPHRASE` themselves, whatever they were before. Otherwise a forgotten value could send the transactions somewhere else than the command says.

RISC Zero also has settings of its own. Two matter here:

- `RISC0_DEV_MODE` makes fake proofs. All programs here are built without that mode, and refuse to run when it is set.
- `RISC0_PROVER` chooses another prover. Leave it unset. Whatever made a proof, it is checked with the same rules.

No setting is a secret. The only key is the one that pays for transactions, and the Stellar CLI keeps it outside this repository.

## What a contract is created with

The network, the validators, the program and the two assets never come from a proof. This prints them from the files in this repository:

```bash
cargo run --release --locked -p ledgervm -- settings testnet native $usdc
```
