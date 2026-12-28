//! Which settings a contract can be created with.

mod common;

use common::*;
use price_consumer::{Config, Error, PriceConsumer};
use soroban_sdk::{BytesN, Env, IntoVal, InvokeError, Symbol};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Creates a contract with one setting changed, and gives its reason if it refuses.
fn create(change: impl Fn(&Env, &mut Config)) -> Result<(), Error> {
    let (env, mut config) = setup(MAINNET);
    change(&env, &mut config);
    // Stellar replaces the error of a constructor with one of its own, so this first asks
    // for it from inside another contract.
    let reason = env.as_contract(&config.verifier, || {
        PriceConsumer::__constructor(env.clone(), config.clone())
    });
    let created = catch_unwind(AssertUnwindSafe(|| deploy(&env, &config)));
    assert_eq!(created.is_ok(), reason.is_ok());
    reason
}

#[test]
fn keeps_its_settings() {
    for example in [MAINNET, TESTNET] {
        let (env, config) = setup(example);
        assert_eq!(deploy(&env, &config).config(), config);
    }
}

#[test]
fn the_constructor_runs_once() {
    let (env, config) = setup(MAINNET);
    let consumer = deploy(&env, &config);
    let other = Config {
        max_age_ms: 120_000,
        ..config.clone()
    };
    let constructor = Symbol::new(&env, "__constructor");
    let again = env.try_invoke_contract::<(), InvokeError>(
        &consumer.address,
        &constructor,
        (other,).into_val(&env),
    );
    assert!(again.is_err());
    assert_eq!(consumer.config(), config);
}

#[test]
fn refuses_a_hash_of_zeros() {
    let zeros = |env: &Env| BytesN::from_array(env, &[0; 32]);
    assert_eq!(
        create(|env, config| config.image_id = zeros(env)),
        Err(Error::ZeroHash)
    );
    assert_eq!(
        create(|env, config| config.network_id = zeros(env)),
        Err(Error::ZeroHash)
    );
    assert_eq!(
        create(|env, config| config.quorum_set_hash = zeros(env)),
        Err(Error::ZeroHash)
    );
}

#[test]
fn refuses_an_asset_priced_in_itself() {
    assert_eq!(
        create(|_, config| config.quote = config.base.clone()),
        Err(Error::SameAsset)
    );
    assert_eq!(
        create(|_, config| config.base = config.quote.clone()),
        Err(Error::SameAsset)
    );
}

#[test]
fn refuses_limits_that_switch_a_check_off() {
    let max_age = |limit| create(move |_, config| config.max_age_ms = limit);
    assert_eq!(max_age(0), Err(Error::BadMaxAge));
    assert_eq!(max_age(10_000), Ok(()));

    let min_duration = |limit| create(move |_, config| config.min_duration_ms = limit);
    assert_eq!(min_duration(0), Err(Error::BadMinDuration));
    assert_eq!(min_duration(1), Ok(()));
    // As long as `max_age_ms`, and one more.
    assert_eq!(min_duration(60_000), Ok(()));
    assert_eq!(min_duration(60_001), Err(Error::BadMinDuration));

    let min_volume = |limit| create(move |_, config| config.min_base_volume = limit);
    assert_eq!(min_volume(0), Err(Error::BadMinVolume));
    assert_eq!(min_volume(1), Ok(()));

    let max_deviation = |limit| create(move |_, config| config.max_deviation_bps = limit);
    assert_eq!(max_deviation(0), Ok(()));
    assert_eq!(max_deviation(1_000), Ok(()));
    assert_eq!(max_deviation(1_001), Err(Error::BadMaxDeviation));
    assert_eq!(max_deviation(u32::MAX), Err(Error::BadMaxDeviation));
}

/// The 48 bytes of an asset.
fn asset(kind: [u8; 4], code: &[u8], issuer: u8) -> [u8; 48] {
    let mut id = [issuer; 48];
    id[..4].copy_from_slice(&kind);
    id[4..16].fill(0);
    id[4..4 + code.len()].copy_from_slice(code);
    id
}

/// No journal can ever name such an asset, so the contract would refuse everything.
#[test]
fn refuses_bytes_that_name_no_asset() {
    let short = [0, 0, 0, 1];
    let long = [0, 0, 0, 2];
    for good in [
        asset(short, b"A", 7),
        asset(short, b"yUS9", 7),
        asset(long, b"yUSDC", 7),
        asset(long, b"ABCDEFGHIJ12", 7),
    ] {
        let as_base = create(|env, config| config.base = BytesN::from_array(env, &good));
        assert_eq!(as_base, Ok(()));
        let as_quote = create(|env, config| config.quote = BytesN::from_array(env, &good));
        assert_eq!(as_quote, Ok(()));
    }
    for bad in [
        asset([0, 0, 0, 0], b"", 1), // XLM has no issuer
        asset([0, 0, 0, 0], b"XLM", 0),
        asset([0, 0, 0, 3], b"USDC", 7),
        asset([1, 0, 0, 1], b"USDC", 7),
        asset(short, b"", 7),
        asset(short, b"yUSDC", 7),
        asset(long, b"USDC", 7),
        asset(short, b"US\0C", 7),
        asset(short, b"US-C", 7),
    ] {
        let as_base = create(|env, config| config.base = BytesN::from_array(env, &bad));
        assert_eq!(as_base, Err(Error::NotAnAsset), "{bad:?}");
        let as_quote = create(|env, config| config.quote = BytesN::from_array(env, &bad));
        assert_eq!(as_quote, Err(Error::NotAnAsset), "{bad:?}");
    }
}
