//! The part of SEP-40 that this contract uses. Copy this file into your own project.
//! github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0040.md

use soroban_sdk::{contractclient, contracttype, Address, Env, Symbol, Vec};

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceData {
    pub price: i128,
    /// In seconds. LedgerVM gives the start of the average, not its end.
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asset {
    /// The address of the asset's Stellar Asset Contract.
    Stellar(Address),
    Other(Symbol),
}

#[contractclient(name = "PriceFeedClient")]
#[allow(dead_code)] // Only the client made from it is used.
pub trait PriceFeed {
    /// The asset that prices are given in.
    fn base(env: Env) -> Asset;
    /// The assets that have a price.
    fn assets(env: Env) -> Vec<Asset>;
    fn decimals(env: Env) -> u32;
    fn lastprice(env: Env, asset: Asset) -> Option<PriceData>;
}
