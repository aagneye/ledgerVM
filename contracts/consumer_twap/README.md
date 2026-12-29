# Do not copy this contract for prices

This is our first contract, from [Milestone 3](../../docs/milestone-3.md). It shows that a contract on Stellar can check a RISC Zero proof, and it stays because it is [on testnet](../../README.md#on-stellar). Despite its name it works out no average and reads no price.

**It is unsafe with the price guest.** It does not look at who signed the ledgers. Created with the price guest's image ID, it would record prices from validators that somebody invented.

| You want | Use |
|---|---|
| A contract that keeps proved prices | [`price_consumer`](../price_consumer), described in [price-consumer.md](../../docs/price-consumer.md) |
| A contract that reads such a price | [`example_lending`](../example_lending) |
