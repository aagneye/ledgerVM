//! Checks Stellar ledgers inside the zkVM. It publishes a journal only if every check
//! holds. Otherwise it stops with the reason, and there is nothing to prove.

use std::io::Read;

use risc0_zkvm::guest::env;

fn main() {
    let mut input = Vec::new();
    env::stdin()
        .read_to_end(&mut input)
        .expect("cannot read the input");
    let journal = stellar_auth::check(&input).expect("evidence refused");
    env::commit_slice(&journal.encode());
}
