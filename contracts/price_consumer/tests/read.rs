//! Reads prices: with the contract's own functions, and as SEP-40 describes.

mod common;

use common::*;
use price_consumer::{Config, Error, PriceConsumerClient};
use price_journal::PriceJournal;
use soroban_sdk::{testutils::Ledger, vec, Address, BytesN, Env, Symbol};

/// SEP-40 as its text has it, for a caller that knows nothing else about this contract.
/// github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0040.md, version 0.1.0
mod sep40 {
    use soroban_sdk::{contractclient, contracttype, Address, Env, Symbol, Vec};

    #[contracttype]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct PriceData {
        pub price: i128,
        pub timestamp: u64,
    }

    #[contracttype]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum Asset {
        Stellar(Address),
        Other(Symbol),
    }

    #[contractclient(name = "PriceFeedClient")]
    #[allow(dead_code)] // Only the client made from it is used.
    pub trait PriceFeedTrait {
        fn base(env: Env) -> Asset;
        fn assets(env: Env) -> Vec<Asset>;
        fn decimals(env: Env) -> u32;
        fn resolution(env: Env) -> u32;
        fn price(env: Env, asset: Asset, timestamp: u64) -> Option<PriceData>;
        fn prices(env: Env, asset: Asset, records: u32) -> Option<Vec<PriceData>>;
        fn lastprice(env: Env, asset: Asset) -> Option<PriceData>;
    }
}
use sep40::{Asset, PriceData, PriceFeedClient};

/// Where the assets of `MAINNET` and `TESTNET` live, as `stellar contract id asset` of the
/// Stellar CLI 30.1.0 gives it: XLM and the USDC of each network.
const MAINNET_XLM: &str = "CAS3J7GYLGXMF6TDJBBYYSE3HQ6BBSMLNUQ34T6TZMYMW2EVH34XOWMA";
const MAINNET_USDC: &str = "CCW67TSZV3SSS2HXMBQ5JFGCKJNXKZM7UQUWUZPUTHXSTZLEO7SJMI75";
const TESTNET_XLM: &str = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";
const TESTNET_USDC: &str = "CAWESKKSZGTHOEOQJX22WLZVXVJ5FIH5EYQRXCFKKCZ47L55FZMY7RIS";

fn stellar(env: &Env, address: &str) -> Asset {
    Asset::Stellar(Address::from_str(env, address))
}

/// A contract that has accepted the mainnet journal.
fn mainnet() -> (PriceConsumerClient<'static>, PriceJournal) {
    let (env, config) = setup(MAINNET);
    let consumer = deploy(&env, &config);
    let journal = journal(MAINNET);
    assert_eq!(submit_price(&consumer, &journal), Ok(()));
    (consumer, journal)
}

fn feed(consumer: &PriceConsumerClient) -> PriceFeedClient<'static> {
    PriceFeedClient::new(&consumer.env, &consumer.address)
}

fn fresh_price(consumer: &PriceConsumerClient) -> Result<price_consumer::Price, Error> {
    consumer
        .try_fresh_price()
        .map(|price| price.unwrap())
        .map_err(|refused| refused.unwrap())
}

#[test]
fn has_no_price_before_the_first() {
    let (env, config) = setup(MAINNET);
    let consumer = deploy(&env, &config);
    assert_eq!(consumer.latest(), None);
    assert_eq!(fresh_price(&consumer), Err(Error::NoPrice));
    let xlm = stellar(&env, MAINNET_XLM);
    assert_eq!(feed(&consumer).lastprice(&xlm), None);
    assert_eq!(feed(&consumer).price(&xlm, &NOW), None);
    assert_eq!(feed(&consumer).prices(&xlm, &1), None);
}

/// The settings allow 60 seconds from the start of the TWAP.
#[test]
fn a_price_gets_too_old() {
    let (env, config) = setup(MAINNET);
    let xlm = stellar(&env, MAINNET_XLM);
    for (start_ms, last_second) in [
        (1_798_391_828_000, 1_798_391_888),
        (1_798_391_828_001, 1_798_391_888),
        (1_798_391_828_999, 1_798_391_888),
        (1_798_391_829_000, 1_798_391_889),
    ] {
        env.ledger().set_timestamp(NOW);
        let consumer = deploy(&env, &config);
        let journal = PriceJournal {
            twap_start_ms: start_ms,
            ..journal(MAINNET)
        };
        assert_eq!(submit_price(&consumer, &journal), Ok(()));
        let latest = consumer.latest();
        assert!(latest.is_some());
        let feed = feed(&consumer);

        env.ledger().set_timestamp(last_second);
        assert_eq!(fresh_price(&consumer).ok(), latest);
        assert!(feed.lastprice(&xlm).is_some());

        for later in [last_second + 1, last_second + 1_000_000, u64::MAX] {
            env.ledger().set_timestamp(later);
            assert_eq!(fresh_price(&consumer), Err(Error::TooOld));
            assert_eq!(feed.lastprice(&xlm), None);
            assert_eq!(feed.price(&xlm, &(start_ms / 1000)), None);
            assert_eq!(feed.prices(&xlm, &1), None);
            assert_eq!(consumer.latest(), latest);
        }
    }
}

#[test]
fn new_validators_need_a_new_contract() {
    let (old, first) = mainnet();
    let env = &old.env;
    let xlm = stellar(env, MAINNET_XLM);
    let next = PriceJournal {
        quorum_set_hash: [9; 32],
        end_ledger: first.end_ledger + 20,
        twap_start_ms: first.twap_start_ms + 100_000,
        twap_end_ms: first.twap_end_ms + 100_000,
        ..first
    };
    env.ledger().set_timestamp(NOW + 100);

    // The old contract takes nothing from them, and its last price gets too old.
    assert_eq!(submit_price(&old, &next), Err(Error::WrongQuorumSet));
    assert_eq!(fresh_price(&old), Err(Error::TooOld));
    assert_eq!(feed(&old).lastprice(&xlm), None);

    let config = Config {
        quorum_set_hash: BytesN::from_array(env, &[9; 32]),
        ..old.config()
    };
    let new = deploy(env, &config);
    assert_eq!(submit_price(&new, &next), Ok(()));
    assert_eq!(fresh_price(&new).unwrap().end_ledger, next.end_ledger);
    assert!(feed(&new).lastprice(&xlm).is_some());
    assert_eq!(submit_price(&new, &first), Err(Error::WrongQuorumSet));
}

/// Stands in for the verifier when every proof is of one program.
mod one_program {
    use soroban_sdk::{contract, contractimpl, Bytes, BytesN, Env};

    #[contract]
    pub struct OneProgram;

    #[contractimpl]
    impl OneProgram {
        pub fn __constructor(env: Env, image_id: BytesN<32>) {
            env.storage().instance().set(&0, &image_id);
        }

        pub fn verify(env: Env, _seal: Bytes, image_id: BytesN<32>, _journal: BytesN<32>) {
            let proved: BytesN<32> = env.storage().instance().get(&0).unwrap();
            assert_eq!(image_id, proved);
        }
    }
}

#[test]
fn a_new_program_needs_a_new_contract() {
    let (env, mut config) = setup(MAINNET);
    let xlm = stellar(&env, MAINNET_XLM);
    let first = journal(MAINNET);
    let next = PriceJournal {
        end_ledger: first.end_ledger + 1,
        ..first
    };
    let programs = [image_id(), [9; 32]].map(|id| BytesN::from_array(&env, &id));
    let [old, new] = programs.map(|image_id| {
        config.verifier = env.register(one_program::OneProgram, (image_id.clone(),));
        config.image_id = image_id;
        deploy(&env, &config)
    });
    assert_eq!(submit_price(&old, &first), Ok(()));

    // From now on every proof is of the new program.
    let new_program = new.config().image_id;
    env.as_contract(&old.config().verifier, || {
        env.storage().instance().set(&0, &new_program)
    });
    assert_eq!(submit_price(&old, &next), Err(Error::InvalidProof));
    assert_eq!(submit_price(&new, &next), Ok(()));

    // 60 seconds after the TWAP began, only a newer price would help.
    env.ledger().set_timestamp(first.twap_start_ms / 1000 + 61);
    assert_eq!(fresh_price(&old), Err(Error::TooOld));
    assert_eq!(feed(&old).lastprice(&xlm), None);
}

#[test]
fn everything_can_be_read_for_30_days_without_restoring_it() {
    let (consumer, journal) = mainnet();
    let env = &consumer.env;
    let month = 30 * 24 * 60 * 60 / 5;
    let restored = |read: &dyn Fn(), ledger: u32| {
        env.ledger().set_sequence_number(ledger);
        read();
        env.cost_estimate().resources().disk_read_entries
    };
    let contract = || drop(consumer.config());
    let price = || assert!(consumer.latest().is_some());

    // Every new price starts the 30 days again.
    let next = PriceJournal {
        end_ledger: journal.end_ledger + 1,
        ..journal
    };
    env.ledger().set_sequence_number(1234 + 1000);
    assert_eq!(submit_price(&consumer, &next), Ok(()));
    let last_day = 1234 + 1000 + month;
    assert_eq!(restored(&contract, last_day), 0);
    assert_eq!(restored(&price, last_day), 0);
    // Reading the settings needs the contract, and reading the price needs its record too.
    assert_eq!(restored(&contract, last_day + 1), 1);
    assert_eq!(restored(&price, last_day + 1), 1);
}

#[test]
fn any_sep_40_reader_gets_the_twap() {
    for (example, base, quote) in [
        (MAINNET, MAINNET_XLM, MAINNET_USDC),
        (TESTNET, TESTNET_XLM, TESTNET_USDC),
    ] {
        let (env, mut config) = setup(example);
        env.ledger().set_timestamp(NOW + 120);
        config.max_age_ms = 180_000;
        let consumer = deploy(&env, &config);
        let journal = journal(example);
        assert_eq!(submit_price(&consumer, &journal), Ok(()));
        let feed = feed(&consumer);

        // What SEP-40 calls the base is the asset prices are given in: the journal's quote.
        assert_eq!(feed.base(), stellar(&env, quote));
        let xlm = stellar(&env, base);
        assert_eq!(feed.assets(), vec![&env, xlm.clone()]);
        assert_eq!(feed.decimals(), 14);
        let price = PriceData {
            price: journal.twap as i128,
            timestamp: journal.twap_start_ms / 1000,
        };
        assert_eq!(feed.lastprice(&xlm), Some(price));
    }
}

#[test]
fn sep_40_knows_one_asset() {
    let (consumer, _) = mainnet();
    let env = &consumer.env;
    let feed = feed(&consumer);
    for other in [
        stellar(env, MAINNET_USDC),
        stellar(env, TESTNET_XLM),
        Asset::Stellar(consumer.address.clone()),
        Asset::Other(Symbol::new(env, "XLM")),
    ] {
        assert_eq!(feed.lastprice(&other), None);
        assert_eq!(feed.price(&other, &1_798_391_828), None);
        assert_eq!(feed.prices(&other, &1), None);
    }
}

/// The TWAP runs from 1798391828303 to 1798391843303, and there is no other price.
#[test]
fn sep_40_gives_the_price_of_a_moment() {
    let (consumer, _) = mainnet();
    let env = &consumer.env;
    let feed = feed(&consumer);
    let xlm = stellar(env, MAINNET_XLM);
    let last = feed.lastprice(&xlm);
    assert!(last.is_some());
    for inside in [1_798_391_828, 1_798_391_829, 1_798_391_843] {
        assert_eq!(feed.price(&xlm, &inside), last);
    }
    for outside in [0, 1_798_391_827, 1_798_391_844, NOW, u64::MAX] {
        assert_eq!(feed.price(&xlm, &outside), None);
    }

    assert_eq!(feed.prices(&xlm, &0), None);
    for records in [1, 2, u32::MAX] {
        assert_eq!(
            feed.prices(&xlm, &records),
            last.clone().map(|last| vec![env, last])
        );
    }
}

/// In seconds, and never 0: a reader may divide by it.
#[test]
fn sep_40_gives_the_shortest_time_a_price_covers_as_its_resolution() {
    for (min_duration_ms, resolution) in [
        (10_000, 10),
        (10_001, 11),
        (1, 1),
        (1000 * u32::MAX as u64, u32::MAX),
        (u64::MAX, u32::MAX),
    ] {
        let (env, mut config) = setup(MAINNET);
        config.max_age_ms = u64::MAX;
        config.min_duration_ms = min_duration_ms;
        assert_eq!(feed(&deploy(&env, &config)).resolution(), resolution);
    }
}

/// yUSDC, as an example of a code with more than 4 letters.
#[test]
fn sep_40_finds_assets_with_long_codes() {
    let (env, mut config) = setup(MAINNET);
    let mut id = [0; 48];
    id[3] = 2;
    id[4..9].copy_from_slice(b"yUSDC");
    let issuer = "cd3ada4ce30d2e4ff9f5b917d9c23934 8f4465120b934b63703db5da138b72d9";
    id[16..].copy_from_slice(&bytes(&issuer.replace(' ', "")));
    config.base = BytesN::from_array(&env, &id);
    let address = "CDOFW7HNKLUZRLFZST4EW7V3AV4JI5IHMT6BPXXSY2IEFZ4NE5TWU2P4";
    let feed = feed(&deploy(&env, &config));
    assert_eq!(feed.assets(), vec![&env, stellar(&env, address)]);
}

/// Mainnet prices can be used on testnet, but there the assets have other addresses.
#[test]
fn sep_40_says_nothing_on_another_network() {
    let (env, config) = setup(MAINNET);
    env.ledger().set_network_id(journal(TESTNET).network_id);
    let consumer = deploy(&env, &config);
    assert_eq!(submit_price(&consumer, &journal(MAINNET)), Ok(()));
    assert!(fresh_price(&consumer).is_ok());

    let feed = feed(&consumer);
    assert_eq!(feed.assets(), vec![&env]);
    // Neither the address on this network nor the one on mainnet.
    for xlm in [stellar(&env, TESTNET_XLM), stellar(&env, MAINNET_XLM)] {
        assert_eq!(feed.lastprice(&xlm), None);
        assert_eq!(feed.price(&xlm, &1_798_391_828), None);
        assert_eq!(feed.prices(&xlm, &1), None);
    }
    // SEP-40 leaves no way to say "none" here, so the contract stops with a reason.
    let base = consumer.try_base().map(|base| base.unwrap());
    assert_eq!(base, Err(Ok(Error::WrongNetwork.into())));
}
