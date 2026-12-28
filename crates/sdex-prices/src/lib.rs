//! Average prices from Stellar's own exchange, worked out from nothing but ledgers whose
//! signatures were checked.
//!
//! This runs inside the guest. It also runs anywhere else, with the same answer.

mod average;
#[cfg(test)]
#[path = "../tests/results/mod.rs"]
mod made_up;
mod request;
mod trades;

pub use request::{asset, asset_id, Request};
pub use trades::{LedgerTrades, Trade};

use average::averages;
use ledger_vm_core::Journal;
use price_journal::PriceJournal;
use stellar_auth::Evidence;
use stellar_xdr::{LedgerHeader, Limits, ReadXdr, StellarValueExt, TimePointMs};
use trades::trades_in;

/// Why there is no price.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The Stellar guest would refuse this evidence too, for this reason.
    Evidence(stellar_auth::Error),
    /// The input ends before the evidence begins.
    Truncated,
    /// These bytes name no asset that Stellar could have.
    NotAnAsset,
    /// The price of an asset in itself.
    SameAsset,
    /// This ledger's header or results are not well-formed, or contradict themselves.
    Malformed(u32),
    /// This ledger's closing time is not in milliseconds, disagrees with its seconds, or is
    /// not after that of the ledger before.
    BadCloseTime(u32),
    /// This ledger's results list a fill in the form that ended with protocol 17.
    OldFill(u32),
    /// A fill in this ledger has an amount below zero.
    NegativeAmount(u32),
    /// Nobody traded this pair in these ledgers.
    NoTrades,
    /// Only the last ledger has trades, and no time passes after it.
    NoTime,
    /// A number is too large.
    Overflow,
}

/// Checks the guest's input. Only if all of it holds, and there is a price, is there a
/// journal.
pub fn check(input: &[u8]) -> Result<PriceJournal, Error> {
    let request = Request::decode(input)?;
    let (checked, ledgers) = trades(&request)?;
    let averages = averages(&ledgers)?;
    Ok(PriceJournal {
        network_id: checked.network_id,
        quorum_set_hash: checked.quorum_set_hash,
        checkpoint_id: checked.checkpoint_id,
        start_ledger: checked.start_ledger,
        end_ledger: checked.end_ledger,
        base: request.base,
        quote: request.quote,
        twap_start_ms: averages.twap_start_ms,
        twap_end_ms: averages.twap_end_ms,
        trade_count: averages.trade_count,
        base_volume: averages.base_volume,
        quote_volume: averages.quote_volume,
        twap: averages.twap,
        vwap: averages.vwap,
    })
}

/// Checks the evidence, and only then reads the pair's trades out of it. Gives them for
/// each ledger, after what the Stellar guest would publish.
pub fn trades(request: &Request) -> Result<(Journal, Vec<LedgerTrades>), Error> {
    let checked = stellar_auth::check(request.evidence).map_err(Error::Evidence)?;
    // The same bytes once more. Now it is known that all of them are Stellar's.
    let evidence = Evidence::decode(request.evidence).map_err(Error::Evidence)?;
    let ledgers = (checked.start_ledger..).zip(&evidence.ledgers);
    let trades = ledgers.map(|(number, ledger)| {
        Ok(LedgerTrades {
            ledger: number,
            close_time_ms: close_time_ms(number, &ledger.header)?,
            trades: trades_in(number, &ledger.results, &request.base, &request.quote)?,
        })
    });
    Ok((checked, trades.collect::<Result<_, _>>()?))
}

/// When a ledger closed, in milliseconds since 1970. Protocol 30 put that next to the
/// whole seconds of before (CAP-88), and stellar-core makes sure that the two agree.
fn close_time_ms(ledger: u32, header: &[u8]) -> Result<u64, Error> {
    let value = read::<LedgerHeader>(ledger, header)?.scp_value;
    let TimePointMs(milliseconds) = match value.ext {
        StellarValueExt::SignedMs(ext) => ext.close_time_ms,
        // Its transactions were dropped, but it closed like any other.
        StellarValueExt::EmptyTxSetMs(ext) => ext.close_time_ms,
        // The ledger that brought protocol 30 was agreed on under the rules of 29.
        StellarValueExt::Basic | StellarValueExt::Signed(_) | StellarValueExt::EmptyTxSet(_) => {
            return Err(Error::BadCloseTime(ledger))
        }
    };
    if milliseconds / 1000 != value.close_time.0 {
        return Err(Error::BadCloseTime(ledger));
    }
    Ok(milliseconds)
}

/// Decodes all of `bytes`. Stellar's decoder accepts only one encoding of a value.
fn read<T: ReadXdr>(ledger: u32, bytes: &[u8]) -> Result<T, Error> {
    let limits = Limits {
        depth: 100,
        len: bytes.len(),
    };
    T::from_xdr(bytes, limits).map_err(|_| Error::Malformed(ledger))
}
