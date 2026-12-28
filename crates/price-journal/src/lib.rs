//! What the price guest publishes: version 2 of the journal.
//!
//! Version 1 is in `ledger-vm-core`. That crate is part of two older guests, and any
//! change to it can change their image IDs, so this version has a crate of its own. It
//! needs nothing else, so that a contract can use it too.
#![no_std]

/// An asset by its type, its code and its issuer. All three count: anyone can issue
/// another "USDC".
///
/// | Bytes | Meaning |
/// |---|---|
/// | 0 to 3 | type: 0 is XLM, 1 a code of up to 4 letters, 2 one of 5 to 12 |
/// | 4 to 15 | the code, filled up with zeros |
/// | 16 to 47 | the issuer's Ed25519 key |
///
/// Numbers are big-endian. For XLM all 48 bytes are zero.
pub type AssetId = [u8; 48];

/// What a proof of the price guest says: these are the average prices of `base` in
/// `quote` over all trades of the two on Stellar's own exchange, in these ledgers.
///
/// Encoded in [`PriceJournal::LENGTH`] bytes, with no gaps and every number big-endian.
/// The first 108 bytes mean the same as in version 1:
///
/// | Bytes | Field |
/// |---|---|
/// | 0 to 3 | version of this format, [`PriceJournal::VERSION`] |
/// | 4 to 35 | `network_id` |
/// | 36 to 67 | `quorum_set_hash` |
/// | 68 to 99 | `checkpoint_id` |
/// | 100 to 103 | `start_ledger` |
/// | 104 to 107 | `end_ledger` |
/// | 108 to 155 | `base` |
/// | 156 to 203 | `quote` |
/// | 204 to 211 | `twap_start_ms` |
/// | 212 to 219 | `twap_end_ms` |
/// | 220 to 223 | `trade_count` |
/// | 224 to 239 | `base_volume` |
/// | 240 to 255 | `quote_volume` |
/// | 256 to 271 | `twap` |
/// | 272 to 287 | `vwap` |
/// | 288 to 291 | decimals of both prices, [`PriceJournal::DECIMALS`] |
///
/// The guest does not judge the quorum set. Whoever uses a journal has to compare
/// `network_id` and `quorum_set_hash` with values they approved: anyone can invent
/// validators and have them sign ledgers that never existed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceJournal {
    /// SHA-256 of the network's passphrase.
    pub network_id: [u8; 32],
    /// SHA-256 of the XDR `SCPQuorumSet` whose validators signed.
    pub quorum_set_hash: [u8; 32],
    /// The hash of ledger `end_ledger`.
    pub checkpoint_id: [u8; 32],
    pub start_ledger: u32,
    /// The last ledger, which is in the range too.
    pub end_ledger: u32,
    /// The asset that is priced.
    pub base: AssetId,
    /// The asset it is priced in.
    pub quote: AssetId,
    /// When the first ledger with a trade closed, in milliseconds since 1970. No price is
    /// known before that, so `twap` begins here.
    pub twap_start_ms: u64,
    /// When `end_ledger` closed. `twap` ends here.
    pub twap_end_ms: u64,
    pub trade_count: u32,
    /// How much of `base` was traded, in its smallest unit: 10^-7.
    pub base_volume: u128,
    /// How much of `quote` was paid for it, in its smallest unit: 10^-7.
    pub quote_volume: u128,
    /// The time-weighted average price, rounded down.
    pub twap: u128,
    /// The volume-weighted average price: `quote_volume / base_volume`, rounded down.
    pub vwap: u128,
}

/// Why bytes are not a journal of this version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JournalError {
    /// Not exactly [`PriceJournal::LENGTH`] bytes.
    Length,
    /// Written in another version of the format.
    Version,
    /// Its prices do not have [`PriceJournal::DECIMALS`] decimals.
    Decimals,
}

impl PriceJournal {
    pub const VERSION: u32 = 2;
    /// A price of 1 is the number 10^14.
    pub const DECIMALS: u32 = 14;
    pub const LENGTH: usize = 292;

    pub fn encode(&self) -> [u8; Self::LENGTH] {
        let mut bytes = [0; Self::LENGTH];
        let mut rest = &mut bytes[..];
        let mut write = |field: &[u8]| {
            let (place, after) = core::mem::take(&mut rest).split_at_mut(field.len());
            place.copy_from_slice(field);
            rest = after;
        };
        write(&Self::VERSION.to_be_bytes());
        write(&self.network_id);
        write(&self.quorum_set_hash);
        write(&self.checkpoint_id);
        write(&self.start_ledger.to_be_bytes());
        write(&self.end_ledger.to_be_bytes());
        write(&self.base);
        write(&self.quote);
        write(&self.twap_start_ms.to_be_bytes());
        write(&self.twap_end_ms.to_be_bytes());
        write(&self.trade_count.to_be_bytes());
        write(&self.base_volume.to_be_bytes());
        write(&self.quote_volume.to_be_bytes());
        write(&self.twap.to_be_bytes());
        write(&self.vwap.to_be_bytes());
        write(&Self::DECIMALS.to_be_bytes());
        bytes
    }

    pub fn decode(mut bytes: &[u8]) -> Result<Self, JournalError> {
        let bytes = &mut bytes;
        if u32::from_be_bytes(read(bytes)?) != Self::VERSION {
            return Err(JournalError::Version);
        }
        let journal = Self {
            network_id: read(bytes)?,
            quorum_set_hash: read(bytes)?,
            checkpoint_id: read(bytes)?,
            start_ledger: u32::from_be_bytes(read(bytes)?),
            end_ledger: u32::from_be_bytes(read(bytes)?),
            base: read(bytes)?,
            quote: read(bytes)?,
            twap_start_ms: u64::from_be_bytes(read(bytes)?),
            twap_end_ms: u64::from_be_bytes(read(bytes)?),
            trade_count: u32::from_be_bytes(read(bytes)?),
            base_volume: u128::from_be_bytes(read(bytes)?),
            quote_volume: u128::from_be_bytes(read(bytes)?),
            twap: u128::from_be_bytes(read(bytes)?),
            vwap: u128::from_be_bytes(read(bytes)?),
        };
        if u32::from_be_bytes(read(bytes)?) != Self::DECIMALS {
            return Err(JournalError::Decimals);
        }
        if !bytes.is_empty() {
            return Err(JournalError::Length);
        }
        Ok(journal)
    }
}

/// Takes the next `N` bytes off the front.
fn read<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], JournalError> {
    let (field, rest) = bytes.split_first_chunk().ok_or(JournalError::Length)?;
    *bytes = rest;
    Ok(*field)
}
