//! Works out prices from Stellar's own ledgers, inside the zkVM. It publishes a journal
//! only if every check holds and there is a price. Otherwise it stops with the reason, and
//! there is nothing to prove.

use std::io::Read;

use risc0_zkvm::guest::env;

fn main() {
    let mut input = Vec::new();
    env::stdin()
        .read_to_end(&mut input)
        .expect("cannot read the input");
    let journal = sdex_prices::check(&input).expect("no price");
    env::commit_slice(&journal.encode());
}
