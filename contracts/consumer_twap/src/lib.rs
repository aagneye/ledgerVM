//! The oracle's consumer contract. So far it only recomputes a journal's
//! digest. It does not check proofs yet: that is Milestone 3.
#![no_std]

use soroban_sdk::{contract, contractimpl, Bytes, BytesN, Env};

#[contract]
pub struct ConsumerTwap;

#[contractimpl]
impl ConsumerTwap {
    /// SHA-256 of the journal, computed on chain so no caller's digest is trusted.
    pub fn journal_digest(env: Env, journal: Bytes) -> BytesN<32> {
        env.crypto().sha256(&journal).to_bytes()
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn returns_the_sha256_of_the_journal_bytes() {
        let env = Env::default();
        let client = ConsumerTwapClient::new(&env, &env.register(ConsumerTwap, ()));
        // SHA-256 of "abc", the FIPS 180-2 example.
        let expected = [
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
            0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
            0xf2, 0x00, 0x15, 0xad,
        ];
        let digest = client.journal_digest(&Bytes::from_slice(&env, b"abc"));
        assert_eq!(digest, BytesN::from_array(&env, &expected));
    }
}
