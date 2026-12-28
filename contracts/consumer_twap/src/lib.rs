//! Accepts a result only with a RISC Zero proof that one fixed program produced it.
//!
//! The program and the verifier are set when the contract is created. There is no admin
//! and no way to change them. So far the program only hashes its input, so an accepted
//! journal says nothing about Stellar's ledger.

#![no_std]

use risc0_interface::RiscZeroVerifierClient;
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, Address, Bytes, BytesN, Env,
};

/// A seal starts with four bytes that name the verifier it is for. These are RISC Zero
/// 3.2.0's. Release 3.1.0 has 0xe71e6620, and its verifier accepts forged proofs.
const SELECTOR: [u8; 4] = [0x2f, 0x34, 0xb7, 0x62];

/// How long a new record stays in live storage, at least: 30 days of 5-second ledgers. Then
/// Stellar archives it, and restores it before anything can read it, so it is never lost.
const RECORD_LIFETIME: u32 = 30 * 24 * 60 * 60 / 5;

#[contracttype]
enum Key {
    Verifier,
    ImageId,
    /// The ledger a journal was accepted in, under SHA-256(image ID, journal).
    Accepted(BytesN<32>),
}

#[contracterror]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Error {
    /// The seal was made for another verifier.
    WrongSelector = 1,
    /// The seal does not prove that the program produced this journal.
    InvalidProof = 2,
    /// This journal is on record already.
    AlreadyAccepted = 3,
}

#[contractevent]
pub struct Accepted {
    #[topic]
    pub journal_digest: BytesN<32>,
    pub journal: Bytes,
}

#[contract]
pub struct ConsumerTwap;

#[contractimpl]
impl ConsumerTwap {
    pub fn __constructor(env: Env, verifier: Address, image_id: BytesN<32>) {
        env.storage().instance().set(&Key::Verifier, &verifier);
        env.storage().instance().set(&Key::ImageId, &image_id);
    }

    /// Records `journal` if `seal` proves that the program produced it. Anyone may call this.
    pub fn submit(env: Env, seal: Bytes, journal: Bytes) -> Result<(), Error> {
        if seal.len() < 4 || seal.slice(..4) != Bytes::from_array(&env, &SELECTOR) {
            return Err(Error::WrongSelector);
        }
        let image_id = Self::image_id(env.clone());
        let record = record(&env, &image_id, &journal);
        let records = env.storage().persistent();
        // By journal, not by seal: anyone can turn a valid seal into another valid one.
        if records.has(&record) {
            return Err(Error::AlreadyAccepted);
        }

        let journal_digest = env.crypto().sha256(&journal).to_bytes();
        let verifier = RiscZeroVerifierClient::new(&env, &Self::verifier(env.clone()));
        // For a bad proof the verifier returns an error or, if a point is not on the
        // curve, stops. Only a clean return counts.
        let verified = verifier.try_verify(&seal, &image_id, &journal_digest);
        if !matches!(verified, Ok(Ok(()))) {
            return Err(Error::InvalidProof);
        }

        records.set(&record, &env.ledger().sequence());
        records.extend_ttl(&record, RECORD_LIFETIME, RECORD_LIFETIME);
        Accepted {
            journal_digest,
            journal,
        }
        .publish(&env);
        Ok(())
    }

    /// The ledger in which `journal` was accepted, if it was.
    pub fn accepted_at(env: Env, journal: Bytes) -> Option<u32> {
        let record = record(&env, &Self::image_id(env.clone()), &journal);
        env.storage().persistent().get(&record)
    }

    /// The program whose results are accepted.
    pub fn image_id(env: Env) -> BytesN<32> {
        env.storage().instance().get(&Key::ImageId).unwrap()
    }

    /// The contract that checks the proofs.
    pub fn verifier(env: Env) -> Address {
        env.storage().instance().get(&Key::Verifier).unwrap()
    }
}

fn record(env: &Env, image_id: &BytesN<32>, journal: &Bytes) -> Key {
    let mut bytes = Bytes::from(image_id);
    bytes.append(journal);
    Key::Accepted(env.crypto().sha256(&bytes).to_bytes())
}
