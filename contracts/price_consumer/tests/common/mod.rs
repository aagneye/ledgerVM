//! What the tests share: real journals, settings that fit them, and a stand-in for the
//! verifier.
#![allow(dead_code)] // Each test file uses a part of it.

use price_consumer::{Config, Error, PriceConsumer, PriceConsumerClient};
use price_journal::PriceJournal;
use soroban_sdk::{
    contract, contractimpl, contracttype,
    testutils::{Events, Ledger},
    Address, Bytes, BytesN, Env, IntoVal, Val,
};

/// What the price guest published for four real ledgers of each network: XLM in USDC.
pub const MAINNET: &str = include_str!("../../../../test-data/pubnet/prices.json");
pub const TESTNET: &str = include_str!("../../../../test-data/testnet/prices.json");

/// A real proof, but of the tiny guest from Milestone 1. `real_proof.rs` has one of the price guest.
pub const PROOF: &str = include_str!("../../../../proofs/milestone-2/proof.json");

/// Seven seconds after the last ledger of `MAINNET` closed, at 1798391843303 ms.
pub const NOW: u64 = 1_798_391_850;

pub fn bytes(hex: &str) -> Vec<u8> {
    hex::decode(hex.trim()).unwrap()
}

pub fn field(example: &str, name: &str) -> Vec<u8> {
    let example: serde_json::Value = serde_json::from_str(example).unwrap();
    bytes(example[name].as_str().unwrap())
}

pub fn journal(example: &str) -> PriceJournal {
    PriceJournal::decode(&field(example, "journal")).unwrap()
}

/// The image ID as the price guest's build wrote it.
pub fn image_id() -> [u8; 32] {
    let id = bytes(include_str!("../../../../methods/price-guest/IMAGE_ID"));
    id.try_into().unwrap()
}

/// Settings that accept `example`, on the network it is from.
pub fn setup(example: &str) -> (Env, Config) {
    let env = Env::default();
    let journal = journal(example);
    env.ledger().set_network_id(journal.network_id);
    env.ledger().set_timestamp(NOW);
    env.ledger().set_sequence_number(1234);
    let config = Config {
        verifier: env.register(StandIn, (Answer::Nothing,)),
        image_id: BytesN::from_array(&env, &image_id()),
        network_id: BytesN::from_array(&env, &journal.network_id),
        quorum_set_hash: BytesN::from_array(&env, &journal.quorum_set_hash),
        base: BytesN::from_array(&env, &journal.base),
        quote: BytesN::from_array(&env, &journal.quote),
        max_age_ms: 60_000,
        min_duration_ms: 10_000,
        min_base_volume: 1_000_000,
        max_deviation_bps: 100,
    };
    (env, config)
}

pub fn deploy(env: &Env, config: &Config) -> PriceConsumerClient<'static> {
    let consumer = env.register(PriceConsumer, (config.clone(),));
    PriceConsumerClient::new(env, &consumer)
}

/// Submits any bytes. If they are refused, also checks that nothing is left of the attempt.
pub fn submit(consumer: &PriceConsumerClient, seal: &[u8], journal: &[u8]) -> Result<(), Error> {
    let env = &consumer.env;
    let before = env.to_ledger_snapshot();
    let answer = consumer
        .try_submit(
            &Bytes::from_slice(env, seal),
            &Bytes::from_slice(env, journal),
        )
        .map(|accepted| accepted.unwrap())
        .map_err(|refused| refused.expect("the contract stopped without giving a reason"));
    if answer.is_err() {
        assert!(env.events().all().events().is_empty());
        assert!(env.to_ledger_snapshot() == before, "storage changed");
    }
    answer
}

/// Submits a journal with a seal that has the right selector.
pub fn submit_price(consumer: &PriceConsumerClient, journal: &PriceJournal) -> Result<(), Error> {
    submit(consumer, &field(PROOF, "seal"), &journal.encode())
}

/// Stands in for the verifier, and gives the answer it was created with. The real one says
/// yes by returning nothing.
#[contract]
pub struct StandIn;

#[contracttype]
#[derive(Clone, Copy, Debug)]
pub enum Answer {
    Nothing,
    False,
    True,
    UnknownError,
    Stop,
}

#[contractimpl]
impl StandIn {
    pub fn __constructor(env: Env, answer: Answer) {
        env.storage().instance().set(&0, &answer);
    }

    pub fn verify(env: Env, _seal: Bytes, _image_id: BytesN<32>, _journal: BytesN<32>) -> Val {
        match env.storage().instance().get(&0).unwrap() {
            Answer::Nothing => ().into_val(&env),
            Answer::False => false.into_val(&env),
            Answer::True => true.into_val(&env),
            Answer::UnknownError => soroban_sdk::Error::from_contract_error(99).into_val(&env),
            Answer::Stop => panic!("stopped"),
        }
    }
}

/// A verifier that gives this answer instead of a yes.
pub fn verifier(env: &Env, answer: Answer) -> Address {
    env.register(StandIn, (answer,))
}
