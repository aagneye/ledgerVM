use risc0_zkvm::guest::env;
use risc0_zkvm::sha::{Impl, Sha256};

/// Reads some bytes and publishes their SHA-256 digest, nothing else.
fn main() {
    let input: Vec<u8> = env::read();
    let digest = Impl::hash_bytes(&input);
    env::commit_slice(digest.as_bytes());
}
