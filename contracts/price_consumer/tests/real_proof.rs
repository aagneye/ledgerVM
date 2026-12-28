//! The real verifier and a real proof of a price: what happens on Stellar, without a network.

mod common;

use common::*;
use groth16_verifier::RiscZeroGroth16Verifier;
use price_consumer::{Error, PriceConsumerClient};
use soroban_sdk::testutils::Ledger;

/// Made from the ledgers in test-data/testnet.
const PROOF_OF_A_PRICE: &str =
    include_str!("../../../proofs/milestone-6/testnet-6473657-6473660/proof.json");

fn consumer() -> PriceConsumerClient<'static> {
    let (env, mut config) = setup(TESTNET);
    // These ledgers closed two minutes later than the ones on mainnet.
    env.ledger().set_timestamp(NOW + 120);
    config.max_age_ms = 180_000;
    config.verifier = env.register(RiscZeroGroth16Verifier, ());
    deploy(&env, &config)
}

#[test]
fn accepts_a_real_proof_of_a_price_once() {
    let consumer = consumer();
    let (seal, proved) = (
        field(PROOF_OF_A_PRICE, "seal"),
        field(PROOF_OF_A_PRICE, "journal"),
    );
    assert_eq!(submit(&consumer, &seal, &proved), Ok(()));

    // What the guest gives without a proof, from the same ledgers.
    let expected = journal(TESTNET);
    let price = consumer.fresh_price();
    assert_eq!(price.twap, expected.twap as i128);
    assert_eq!(price.vwap, expected.vwap as i128);
    assert_eq!(price.end_ledger, expected.end_ledger);
    assert_eq!(
        price.journal_digest.to_array()[..],
        field(TESTNET, "journal_digest")[..]
    );

    assert_eq!(
        submit(&consumer, &seal, &proved),
        Err(Error::AlreadyAccepted)
    );
    assert_eq!(consumer.fresh_price(), price);
}

/// The contract cannot tell a changed price from the real one by itself. The proof can.
#[test]
fn refuses_a_real_proof_with_anything_changed() {
    let consumer = consumer();
    let (seal, proved) = (
        field(PROOF_OF_A_PRICE, "seal"),
        field(PROOF_OF_A_PRICE, "journal"),
    );
    // Network, pair and so on are caught before the proof is looked at. The checkpoint, the
    // volumes and the prices are not.
    let mut refused_by_the_proof = 0;
    for byte in 0..proved.len() {
        let mut changed = proved.clone();
        changed[byte] ^= 1;
        let answer = submit(&consumer, &seal, &changed);
        assert!(answer.is_err(), "journal byte {byte}");
        refused_by_the_proof += usize::from(answer == Err(Error::InvalidProof));
    }
    assert!(refused_by_the_proof > 50, "{refused_by_the_proof}");

    let refuses = |byte: usize, bit: u8| {
        let mut changed = seal.clone();
        changed[byte] ^= bit;
        let answer = submit(&consumer, &changed, &proved);
        assert_eq!(
            answer,
            Err(Error::InvalidProof),
            "seal byte {byte}, {bit:#x}"
        );
    };
    for byte in 4..seal.len() {
        refuses(byte, 1);
    }
    // The highest bits of the proof's eight numbers. RISC Zero's own checker ignores some of
    // them, so there one proof has several spellings.
    for number in 0..8 {
        refuses(4 + 32 * number, 0x80);
        refuses(4 + 32 * number, 0x40);
    }
    assert_eq!(consumer.latest(), None);
    assert_eq!(submit(&consumer, &seal, &proved), Ok(()));
}
