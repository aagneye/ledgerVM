//! Checks Stellar ledgers without trusting whoever hands them over.
//!
//! This runs inside the guest. It also runs anywhere else, with the same answer.

mod chain;
mod evidence;

pub use chain::{check_chain, Chain, PROTOCOL};
pub use evidence::{Evidence, Ledger};

use sha2::{Digest, Sha256};
use stellar_xdr::{Limits, ReadXdr};

/// Why evidence was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The input ends too early.
    Truncated,
    /// The input goes on after its end.
    TrailingBytes,
    /// Not a well-formed one of these.
    Malformed(&'static str),
    /// There is no ledger to check.
    NoLedgers,
    /// A ledger of a protocol version that these rules were not checked against.
    UnsupportedProtocol(u32),
    /// This ledger does not name the one before it as its parent.
    BrokenChain(u32),
    /// This ledger's number is not the next one.
    WrongSequence(u32),
    /// The results are not the ones this ledger's header commits to.
    WrongResults(u32),
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Decodes all of `bytes`. Stellar's decoder accepts only one encoding of a value.
fn read<T: ReadXdr>(bytes: &[u8], what: &'static str) -> Result<T, Error> {
    let limits = Limits {
        depth: 100,
        len: bytes.len(),
    };
    T::from_xdr(bytes, limits).map_err(|_| Error::Malformed(what))
}
