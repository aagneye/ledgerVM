//! An example to copy: how much may somebody borrow against their collateral?
//!
//! It reads the price through SEP-40, Stellar's standard interface for oracles. It moves no
//! money, and it is not a finished lending contract.

#![no_std]

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env};

pub mod sep40;
use sep40::{Asset, PriceFeedClient};

#[contracttype]
enum Key {
    Settings,
    Oracle,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Who may point this contract to another oracle.
    pub admin: Address,
    /// What people leave here, and what they borrow: the addresses of the assets' contracts.
    pub collateral: Address,
    pub dollar: Address,
}

#[contracterror]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The oracle has no price, or only one that is too old. Do not lend.
    NoPrice = 1,
    /// The oracle does not give the price of the collateral in dollars.
    WrongOracle = 2,
    NegativeAmount = 3,
    TooLarge = 4,
}

#[contract]
pub struct ExampleLending;

#[contractimpl]
impl ExampleLending {
    pub fn __constructor(env: Env, settings: Settings, oracle: Address) -> Result<(), Error> {
        env.storage().instance().set(&Key::Settings, &settings);
        use_oracle(&env, &settings, &oracle)
    }

    /// Nobody can change a LedgerVM price contract. When Stellar's validators change, a new one
    /// takes its place at another address, and this contract has to be able to follow.
    pub fn set_oracle(env: Env, oracle: Address) -> Result<(), Error> {
        let settings = settings(&env);
        settings.admin.require_auth();
        use_oracle(&env, &settings, &oracle)
    }

    /// How many dollars somebody may borrow against this much collateral: half its value.
    /// Both amounts have seven decimals, as all amounts of classic assets do.
    pub fn borrow_limit(env: Env, collateral: i128) -> Result<i128, Error> {
        if collateral < 0 {
            return Err(Error::NegativeAmount);
        }
        let oracle: Address = env.storage().instance().get(&Key::Oracle).unwrap();
        let oracle = PriceFeedClient::new(&env, &oracle);
        // LedgerVM's contract gives no price once it is too old. Other oracles may give an old
        // one: with those, compare `timestamp` with `env.ledger().timestamp()` here.
        let last = oracle.lastprice(&Asset::Stellar(settings(&env).collateral));
        let price = last.ok_or(Error::NoPrice)?.price;
        if price <= 0 {
            return Err(Error::NoPrice);
        }
        let one = 10i128.checked_pow(oracle.decimals());
        let value = collateral.checked_mul(price).ok_or(Error::TooLarge)?;
        Ok(value / one.ok_or(Error::TooLarge)? / 2)
    }
}

fn settings(env: &Env) -> Settings {
    // The constructor stored them.
    env.storage().instance().get(&Key::Settings).unwrap()
}

/// Stores the oracle, if it prices the collateral in dollars. The other way round is an easy
/// mistake: SEP-40 calls the dollar the base, and others call the collateral that.
fn use_oracle(env: &Env, settings: &Settings, oracle: &Address) -> Result<(), Error> {
    let feed = PriceFeedClient::new(env, oracle);
    let collateral = Asset::Stellar(settings.collateral.clone());
    let dollar = Asset::Stellar(settings.dollar.clone());
    // The assets first: on the wrong network LedgerVM's contract has none, and no base either.
    if !feed.assets().contains(collateral) || feed.base() != dollar {
        return Err(Error::WrongOracle);
    }
    env.storage().instance().set(&Key::Oracle, oracle);
    Ok(())
}
