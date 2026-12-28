//! Keeps the latest average price of one asset in another. It takes a new one only with a
//! RISC Zero proof that the price guest worked it out.
//!
//! A valid proof says that the calculation is right, not that the price is useful. This
//! contract also checks everything that docs/prices.md asks a contract to check. The limits
//! are set when it is created. There is no admin and no way to change them.

#![no_std]

use price_journal::{AssetId, JournalError, PriceJournal};
use risc0_interface::RiscZeroVerifierClient;
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, vec,
    Address, Bytes, BytesN, Env, Symbol, Vec,
};

/// A seal starts with four bytes that name the verifier it is for. These are RISC Zero
/// 3.2.0's. Release 3.1.0 has 0xe71e6620, and its verifier accepts forged proofs.
const SELECTOR: [u8; 4] = [0x2f, 0x34, 0xb7, 0x62];

/// How long the price and the contract stay in live storage after a new price, at least:
/// 30 days of 5-second ledgers. Then Stellar archives them, and restores them before
/// anything can read them, so they are never lost.
const RECORD_LIFETIME: u32 = 30 * 24 * 60 * 60 / 5;

#[contracttype]
enum Key {
    Config,
    Latest,
}

/// What the contract trusts, and the limits a price has to keep.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The contract that checks the proofs.
    pub verifier: Address,
    /// The price guest's.
    pub image_id: BytesN<32>,
    /// SHA-256 of the passphrase of the network the trades are from.
    pub network_id: BytesN<32>,
    /// SHA-256 of the quorum set whose validators must have signed.
    pub quorum_set_hash: BytesN<32>,
    /// The asset that is priced, in the journal's 48 bytes.
    pub base: BytesN<48>,
    /// The asset it is priced in.
    pub quote: BytesN<48>,
    /// How long ago the TWAP may have begun. Not when it ended: the last trade behind it can
    /// be as old as its start, and the journal does not say.
    pub max_age_ms: u64,
    /// The shortest time a TWAP may cover.
    pub min_duration_ms: u64,
    /// The smallest volume, in 10^-7 of the base asset. It makes the VWAP hard to move.
    pub min_base_volume: u128,
    /// How far the TWAP may be from the VWAP, in hundredths of a percent of the VWAP. Nothing
    /// else keeps one tiny trade from setting the TWAP.
    pub max_deviation_bps: u32,
}

/// An accepted price. Both averages have 14 decimals.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Price {
    pub twap: i128,
    pub vwap: i128,
    /// When the TWAP begins. The last trade behind it can be this old.
    pub start_ms: u64,
    pub end_ms: u64,
    pub start_ledger: u32,
    pub end_ledger: u32,
    pub trade_count: u32,
    pub base_volume: u128,
    pub quote_volume: u128,
    /// The hash of ledger `end_ledger`.
    pub checkpoint_id: BytesN<32>,
    pub journal_digest: BytesN<32>,
    /// The ledger this contract accepted it in.
    pub accepted_at: u32,
}

/// SEP-40's name for an asset.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asset {
    Stellar(Address),
    Other(Symbol),
}

/// SEP-40's form of a price.
#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceData {
    pub price: i128,
    pub timestamp: u64,
}

/// The first three have the same numbers as in `consumer_twap`.
#[contracterror]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Error {
    /// The seal was made for another verifier.
    WrongSelector = 1,
    /// The seal does not prove that the program produced this journal.
    InvalidProof = 2,
    /// This journal is the one on record.
    AlreadyAccepted = 3,
    /// The journal does not have 292 bytes.
    WrongLength = 4,
    /// The journal is not written in version 2 of the format.
    WrongVersion = 5,
    /// The journal's prices do not have 14 decimals.
    WrongDecimals = 6,
    /// The trades are from another network. `base` also says this if the contract itself runs
    /// on another one.
    WrongNetwork = 7,
    /// Other validators signed.
    WrongQuorumSet = 8,
    /// Another asset was priced.
    WrongBase = 9,
    /// It was priced in another asset.
    WrongQuote = 10,
    /// The TWAP or the VWAP is 0.
    ZeroPrice = 11,
    /// The TWAP or the VWAP does not fit in an `i128`.
    PriceTooLarge = 12,
    /// The TWAP does not end after it begins.
    NoTime = 13,
    /// The TWAP ends later than now.
    InFuture = 14,
    /// The TWAP began too long ago.
    TooOld = 15,
    /// The TWAP covers too little time.
    TooShort = 16,
    /// Too little was traded.
    VolumeTooSmall = 17,
    /// The TWAP and the VWAP are too far apart.
    TooFarApart = 18,
    /// The price on record ends in the same ledger or a later one.
    NotNewer = 19,
    /// No price has been accepted yet.
    NoPrice = 20,
    /// Setting: a hash is only zeros.
    ZeroHash = 21,
    /// Setting: 48 bytes that name no asset.
    NotAnAsset = 22,
    /// Setting: an asset priced in itself.
    SameAsset = 23,
    /// Setting: `max_age_ms` is 0.
    BadMaxAge = 24,
    /// Setting: `min_duration_ms` is 0, or longer than `max_age_ms`.
    BadMinDuration = 25,
    /// Setting: `min_base_volume` is 0.
    BadMinVolume = 26,
    /// Setting: `max_deviation_bps` is over 1000, which is 10%.
    BadMaxDeviation = 27,
}

#[contractevent]
pub struct Accepted {
    #[topic]
    pub journal_digest: BytesN<32>,
    pub price: Price,
}

#[contract]
pub struct PriceConsumer;

#[contractimpl]
impl PriceConsumer {
    /// Refuses settings that can never work, or that switch a check off.
    pub fn __constructor(env: Env, config: Config) -> Result<(), Error> {
        let zeros = BytesN::from_array(&env, &[0; 32]);
        for hash in [
            &config.image_id,
            &config.network_id,
            &config.quorum_set_hash,
        ] {
            require(*hash != zeros, Error::ZeroHash)?;
        }
        for asset in [&config.base, &config.quote] {
            require(is_asset(&asset.to_array()), Error::NotAnAsset)?;
        }
        require(config.base != config.quote, Error::SameAsset)?;
        require(config.max_age_ms > 0, Error::BadMaxAge)?;
        let durations = 1..=config.max_age_ms;
        require(
            durations.contains(&config.min_duration_ms),
            Error::BadMinDuration,
        )?;
        require(config.min_base_volume > 0, Error::BadMinVolume)?;
        require(config.max_deviation_bps <= 1_000, Error::BadMaxDeviation)?;
        env.storage().instance().set(&Key::Config, &config);
        Ok(())
    }

    /// Records the price in `journal` if it keeps every rule, and `seal` proves that the
    /// price guest produced it. Anyone may call this.
    pub fn submit(env: Env, seal: Bytes, journal: Bytes) -> Result<(), Error> {
        if seal.len() < 4 || seal.slice(..4) != Bytes::from_array(&env, &SELECTOR) {
            return Err(Error::WrongSelector);
        }
        let config = Self::config(env.clone());
        let fields: [u8; PriceJournal::LENGTH] =
            (&journal).try_into().map_err(|_| Error::WrongLength)?;
        let fields = PriceJournal::decode(&fields)?;
        let (twap, vwap) = check(&env, &config, &fields)?;

        let journal_digest = env.crypto().sha256(&journal).to_bytes();
        // Without this, anyone could put an older price back while its proof is still valid.
        if let Some(latest) = Self::latest(env.clone()) {
            require(
                latest.journal_digest != journal_digest,
                Error::AlreadyAccepted,
            )?;
            require(fields.end_ledger > latest.end_ledger, Error::NotNewer)?;
        }

        // Last, because it costs the most. For a bad proof the verifier returns an error or,
        // if a point is not on the curve, stops. Only a clean return counts.
        let verifier = RiscZeroVerifierClient::new(&env, &config.verifier);
        let verified = verifier.try_verify(&seal, &config.image_id, &journal_digest);
        require(matches!(verified, Ok(Ok(()))), Error::InvalidProof)?;

        let price = Price {
            twap,
            vwap,
            start_ms: fields.twap_start_ms,
            end_ms: fields.twap_end_ms,
            start_ledger: fields.start_ledger,
            end_ledger: fields.end_ledger,
            trade_count: fields.trade_count,
            base_volume: fields.base_volume,
            quote_volume: fields.quote_volume,
            checkpoint_id: BytesN::from_array(&env, &fields.checkpoint_id),
            journal_digest: journal_digest.clone(),
            accepted_at: env.ledger().sequence(),
        };
        let records = env.storage().persistent();
        records.set(&Key::Latest, &price);
        records.extend_ttl(&Key::Latest, RECORD_LIFETIME, RECORD_LIFETIME);
        // The record is of no use without the contract that reads it.
        env.storage()
            .instance()
            .extend_ttl(RECORD_LIFETIME, RECORD_LIFETIME);
        Accepted {
            journal_digest,
            price,
        }
        .publish(&env);
        Ok(())
    }

    /// The last accepted price, however old it is.
    pub fn latest(env: Env) -> Option<Price> {
        env.storage().persistent().get(&Key::Latest)
    }

    /// The last accepted price, unless it is too old by now.
    pub fn fresh_price(env: Env) -> Result<Price, Error> {
        let price = Self::latest(env.clone()).ok_or(Error::NoPrice)?;
        let config = Self::config(env.clone());
        require(is_recent(&env, &config, price.start_ms), Error::TooOld)?;
        Ok(price)
    }

    /// What the contract trusts, and its limits. Nothing can change them.
    pub fn config(env: Env) -> Config {
        env.storage().instance().get(&Key::Config).unwrap()
    }

    // From here on: SEP-40, the interface that Stellar's lending protocols read prices with.
    // github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0040.md

    /// The asset that prices are given in. The journal calls it the quote.
    pub fn base(env: Env) -> Asset {
        let config = Self::config(env.clone());
        // SEP-40 leaves no way to answer "none".
        if !on_pinned_network(&env, &config) {
            panic_with_error!(&env, Error::WrongNetwork);
        }
        stellar_asset(&env, &config.quote)
    }

    /// The asset that is priced. None on another network than the one in the settings: the
    /// same asset has another address there.
    pub fn assets(env: Env) -> Vec<Asset> {
        let config = Self::config(env.clone());
        if !on_pinned_network(&env, &config) {
            return vec![&env];
        }
        vec![&env, stellar_asset(&env, &config.base)]
    }

    pub fn decimals(_env: Env) -> u32 {
        PriceJournal::DECIMALS
    }

    /// The shortest time a price covers, in seconds.
    pub fn resolution(env: Env) -> u32 {
        // Rounded up, because a reader may divide by it. More than 136 years do not fit.
        let seconds = Self::config(env).min_duration_ms.div_ceil(1000);
        u32::try_from(seconds).unwrap_or(u32::MAX)
    }

    /// The TWAP, if `timestamp` is in the time it covers. Only the latest price is kept.
    pub fn price(env: Env, asset: Asset, timestamp: u64) -> Option<PriceData> {
        let last = Self::lastprice(env.clone(), asset)?;
        let end = Self::latest(env)?.end_ms / 1000;
        (last.timestamp..=end).contains(&timestamp).then_some(last)
    }

    /// The last `records` prices, of which only one is kept.
    pub fn prices(env: Env, asset: Asset, records: u32) -> Option<Vec<PriceData>> {
        let last = Self::lastprice(env.clone(), asset)?;
        (records > 0).then(|| vec![&env, last])
    }

    /// The TWAP, unless it is too old by now.
    pub fn lastprice(env: Env, asset: Asset) -> Option<PriceData> {
        if !Self::assets(env.clone()).contains(asset) {
            return None;
        }
        let price = Self::fresh_price(env).ok()?;
        Some(PriceData {
            price: price.twap,
            // The start and not the end, so that a reader who checks the age is never told
            // that a price is younger than the last trade behind it.
            timestamp: price.start_ms / 1000,
        })
    }
}

/// Everything that docs/prices.md asks a contract to check in a journal, except its proof.
/// Returns the TWAP and the VWAP.
fn check(env: &Env, config: &Config, journal: &PriceJournal) -> Result<(i128, i128), Error> {
    // Anyone can invent validators and have them sign prices, or issue another "USDC".
    require(
        journal.network_id == config.network_id.to_array(),
        Error::WrongNetwork,
    )?;
    require(
        journal.quorum_set_hash == config.quorum_set_hash.to_array(),
        Error::WrongQuorumSet,
    )?;
    require(journal.base == config.base.to_array(), Error::WrongBase)?;
    require(journal.quote == config.quote.to_array(), Error::WrongQuote)?;

    // The guest rounds down, so a tiny price becomes 0, and somebody may divide by it.
    require(journal.twap > 0 && journal.vwap > 0, Error::ZeroPrice)?;
    // SEP-40's prices are signed.
    let twap = i128::try_from(journal.twap).map_err(|_| Error::PriceTooLarge)?;
    let vwap = i128::try_from(journal.vwap).map_err(|_| Error::PriceTooLarge)?;

    let (start, end) = (journal.twap_start_ms, journal.twap_end_ms);
    let duration = end.saturating_sub(start);
    require(duration > 0, Error::NoTime)?;
    require(end <= now_ms(env), Error::InFuture)?;
    require(is_recent(env, config, start), Error::TooOld)?;
    require(duration >= config.min_duration_ms, Error::TooShort)?;

    require(
        journal.base_volume >= config.min_base_volume,
        Error::VolumeTooSmall,
    )?;
    // vwap * bps / 10_000, rounded down. Divided first, so that it fits even for the largest
    // price: the constructor allows at most 1_000 bps.
    let bps = u128::from(config.max_deviation_bps);
    let allowed = journal.vwap / 10_000 * bps + journal.vwap % 10_000 * bps / 10_000;
    require(
        journal.twap.abs_diff(journal.vwap) <= allowed,
        Error::TooFarApart,
    )?;
    Ok((twap, vwap))
}

fn require(condition: bool, error: Error) -> Result<(), Error> {
    condition.then_some(()).ok_or(error)
}

/// Contracts see the time in whole seconds. If it ever got too large, every price would be too
/// old, which is the safe side.
fn now_ms(env: &Env) -> u64 {
    env.ledger().timestamp().saturating_mul(1000)
}

/// Whether a TWAP that began at `start_ms` can still be used.
fn is_recent(env: &Env, config: &Config, start_ms: u64) -> bool {
    let age = now_ms(env).checked_sub(start_ms);
    age.is_some_and(|age| age <= config.max_age_ms)
}

/// Whether the price guest can write these bytes for an asset.
fn is_asset(id: &AssetId) -> bool {
    let code = &id[4..16];
    let length = code.iter().position(|byte| *byte == 0).unwrap_or(12);
    let (letters, rest) = code.split_at(length);
    let lengths = match id[..4] {
        [0, 0, 0, 0] => return *id == [0; 48],
        [0, 0, 0, 1] => 1..=4,
        [0, 0, 0, 2] => 5..=12,
        _ => return false,
    };
    lengths.contains(&length)
        && letters.iter().all(u8::is_ascii_alphanumeric)
        && rest.iter().all(|byte| *byte == 0)
}

fn on_pinned_network(env: &Env, config: &Config) -> bool {
    env.ledger().network_id() == config.network_id
}

/// The address of Stellar's own contract for an asset, on the network this runs on.
fn stellar_asset(env: &Env, id: &BytesN<48>) -> Asset {
    let id = id.to_array();
    let mut xdr = Bytes::from_slice(env, &id[..4]);
    // The constructor allows only the types 0, 1 and 2. XLM, type 0, is nothing but its type.
    if id[3] != 0 {
        // Stellar's XDR gives a short code 4 bytes and not 12, and writes the type of the
        // issuer's key, which is 0, before the key.
        xdr.extend_from_slice(if id[3] == 1 { &id[4..8] } else { &id[4..16] });
        xdr.extend_from_slice(&[0; 4]);
        xdr.extend_from_slice(&id[16..]);
    }
    Asset::Stellar(env.deployer().with_stellar_asset(xdr).deployed_address())
}

impl From<JournalError> for Error {
    fn from(error: JournalError) -> Self {
        match error {
            JournalError::Length => Self::WrongLength,
            JournalError::Version => Self::WrongVersion,
            JournalError::Decimals => Self::WrongDecimals,
        }
    }
}
