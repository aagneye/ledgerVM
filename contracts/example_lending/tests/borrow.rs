//! The example against the real price contract with a real proof, and against a made-up oracle
//! for what a real one does not give.

use example_lending::{
    sep40::{Asset, PriceData},
    Error, ExampleLending, ExampleLendingClient, Settings,
};
use groth16_verifier::RiscZeroGroth16Verifier;
use price_consumer::{Config, PriceConsumer, PriceConsumerClient};
use price_journal::PriceJournal;
use soroban_sdk::{
    contract, contractimpl,
    testutils::{Address as _, Ledger, MockAuth, MockAuthInvoke},
    vec, Address, Bytes, BytesN, Env, IntoVal, Vec,
};

/// A proof of the price of XLM in USDC, from four testnet ledgers.
const PROOF: &str = include_str!("../../../proofs/milestone-6/testnet-6473657-6473660/proof.json");
const IMAGE_ID: &str = include_str!("../../../methods/price-guest/IMAGE_ID");
const XLM: &str = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";
const USDC: &str = "CAWESKKSZGTHOEOQJX22WLZVXVJ5FIH5EYQRXCFKKCZ47L55FZMY7RIS";
/// 1,000 XLM. Amounts on Stellar have seven decimals.
const THOUSAND: i128 = 10_000_000_000;

fn field(name: &str) -> std::vec::Vec<u8> {
    let proof: serde_json::Value = serde_json::from_str(PROOF).unwrap();
    hex::decode(proof[name].as_str().unwrap()).unwrap()
}

/// The network of the proof, a minute after its last ledger.
fn testnet() -> (Env, PriceJournal) {
    let env = Env::default();
    let journal = PriceJournal::decode(&field("journal")).unwrap();
    env.ledger().set_network_id(journal.network_id);
    env.ledger().set_timestamp(journal.twap_end_ms / 1000 + 60);
    (env, journal)
}

/// A price contract for `base` in `quote` that takes prices up to three minutes old.
fn oracle(env: &Env, journal: &PriceJournal, base: &[u8; 48], quote: &[u8; 48]) -> Address {
    let mut image_id = [0; 32];
    hex::decode_to_slice(IMAGE_ID.trim(), &mut image_id).unwrap();
    let config = Config {
        verifier: env.register(RiscZeroGroth16Verifier, ()),
        image_id: BytesN::from_array(env, &image_id),
        network_id: BytesN::from_array(env, &journal.network_id),
        quorum_set_hash: BytesN::from_array(env, &journal.quorum_set_hash),
        base: BytesN::from_array(env, base),
        quote: BytesN::from_array(env, quote),
        max_age_ms: 180_000,
        min_duration_ms: 10_000,
        min_base_volume: 1,
        max_deviation_bps: 100,
    };
    env.register(PriceConsumer, (config,))
}

fn settings(env: &Env) -> Settings {
    Settings {
        admin: Address::generate(env),
        collateral: Address::from_str(env, XLM),
        dollar: Address::from_str(env, USDC),
    }
}

fn lending(env: &Env, oracle: &Address) -> ExampleLendingClient<'static> {
    let contract = env.register(ExampleLending, (settings(env), oracle.clone()));
    ExampleLendingClient::new(env, &contract)
}

fn limit(lending: &ExampleLendingClient, collateral: i128) -> Result<i128, Error> {
    lending
        .try_borrow_limit(&collateral)
        .map(|limit| limit.unwrap())
        .map_err(|refused| refused.unwrap())
}

#[test]
fn lends_against_a_price_that_was_proved() {
    let (env, journal) = testnet();
    let oracle = oracle(&env, &journal, &journal.base, &journal.quote);
    let lending = lending(&env, &oracle);
    assert_eq!(limit(&lending, THOUSAND), Err(Error::NoPrice));

    PriceConsumerClient::new(&env, &oracle).submit(
        &Bytes::from_slice(&env, &field("seal")),
        &Bytes::from_slice(&env, &field("journal")),
    );
    // Half of what 1,000 XLM are worth. The average has 14 decimals.
    let expected = journal.twap as i128 * 1_000 / 2 / 10_000_000;
    assert_eq!(limit(&lending, THOUSAND), Ok(expected));
    assert!(expected > 0);

    // The age counts from the start of the average.
    let last = (journal.twap_start_ms + 180_000) / 1000;
    env.ledger().set_timestamp(last);
    assert_eq!(limit(&lending, THOUSAND), Ok(expected));
    env.ledger().set_timestamp(last + 1);
    assert_eq!(limit(&lending, THOUSAND), Err(Error::NoPrice));
}

/// Otherwise somebody could borrow against the price of a dollar in XLM.
#[test]
fn refuses_an_oracle_for_another_pair() {
    let (env, journal) = testnet();
    env.mock_all_auths();
    let right = oracle(&env, &journal, &journal.base, &journal.quote);
    let reversed = oracle(&env, &journal, &journal.quote, &journal.base);
    // XLM too, but in the USDC of another issuer.
    let mut other_dollar = journal.quote;
    other_dollar[47] ^= 1;
    let other = oracle(&env, &journal, &journal.base, &other_dollar);
    let lending = lending(&env, &right);
    for wrong in [reversed, other] {
        assert_eq!(lending.try_set_oracle(&wrong), Err(Ok(Error::WrongOracle)));
    }
    // On another network the price contract names no asset.
    env.ledger().set_network_id([1; 32]);
    assert_eq!(lending.try_set_oracle(&right), Err(Ok(Error::WrongOracle)));
}

#[test]
fn only_the_admin_changes_the_oracle() {
    let (env, _) = testnet();
    let settings = settings(&env);
    let first = made_up(&env, 1);
    let contract = env.register(ExampleLending, (settings.clone(), first));
    let lending = ExampleLendingClient::new(&env, &contract);
    let second = made_up(&env, 4 * 10i128.pow(14));

    let signed_by = |who: &Address| {
        let invoke = MockAuthInvoke {
            contract: &contract,
            fn_name: "set_oracle",
            args: (second.clone(),).into_val(&env),
            sub_invokes: &[],
        };
        let auth = MockAuth {
            address: who,
            invoke: &invoke,
        };
        lending.mock_auths(&[auth]).try_set_oracle(&second).is_ok()
    };
    assert!(!signed_by(&Address::generate(&env)));
    assert_eq!(limit(&lending, THOUSAND), Ok(0));
    assert!(signed_by(&settings.admin));
    assert_eq!(limit(&lending, THOUSAND), Ok(2 * THOUSAND));
}

#[test]
fn rounds_down_and_refuses_what_makes_no_sense() {
    let (env, _) = testnet();
    let one_dollar = 10i128.pow(14);
    let lend = |price, collateral| limit(&lending(&env, &made_up(&env, price)), collateral);
    assert_eq!(lend(one_dollar, 0), Ok(0));
    assert_eq!(lend(one_dollar, 1), Ok(0));
    assert_eq!(lend(one_dollar, 5), Ok(2));
    assert_eq!(lend(one_dollar, -1), Err(Error::NegativeAmount));
    assert_eq!(lend(0, THOUSAND), Err(Error::NoPrice));
    assert_eq!(lend(-one_dollar, THOUSAND), Err(Error::NoPrice));
    assert_eq!(lend(i128::MAX, 2), Err(Error::TooLarge));
}

/// An oracle that says whatever it was created with.
#[contract]
struct MadeUp;

#[contractimpl]
impl MadeUp {
    pub fn __constructor(env: Env, price: i128) {
        env.storage().instance().set(&0, &price);
    }

    pub fn base(env: Env) -> Asset {
        Asset::Stellar(Address::from_str(&env, USDC))
    }

    pub fn assets(env: Env) -> Vec<Asset> {
        vec![&env, Asset::Stellar(Address::from_str(&env, XLM))]
    }

    pub fn decimals(_env: Env) -> u32 {
        14
    }

    pub fn lastprice(env: Env, _asset: Asset) -> Option<PriceData> {
        let price = env.storage().instance().get(&0).unwrap();
        Some(PriceData {
            price,
            timestamp: env.ledger().timestamp(),
        })
    }
}

fn made_up(env: &Env, price: i128) -> Address {
    env.register(MadeUp, (price,))
}
