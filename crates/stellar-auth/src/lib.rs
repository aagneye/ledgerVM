//! Checks Stellar ledgers without trusting whoever hands them over.
//!
//! This runs inside the guest. It also runs anywhere else, with the same answer.

mod chain;
mod consensus;
mod evidence;

pub use chain::{check_chain, Chain, PROTOCOL};
pub use consensus::check_consensus;
pub use evidence::{Evidence, Ledger};

use ledger_vm_core::Journal;
use sha2::{Digest, Sha256};
use stellar_xdr::{Limits, ReadXdr};

/// The passphrase of the public network, "mainnet".
pub const PUBLIC: &str = "Public Global Stellar Network ; September 2015";
/// The passphrase of the test network.
pub const TESTNET: &str = "Test SDF Network ; September 2015";

/// Why evidence was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The input ends too early.
    Truncated,
    /// The input goes on after its end.
    TrailingBytes,
    /// Not a well-formed one of these.
    Malformed(&'static str),
    /// Neither the public network nor the test network.
    UnknownNetwork,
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
    /// A quorum set that Stellar Core would refuse.
    BadQuorumSet,
    /// A vote that does not finalise a ledger.
    NotFinal,
    /// A vote about another ledger than the one after the last.
    WrongSlot,
    /// The validator votes under another quorum set than the one in the evidence.
    OtherQuorumSet,
    /// The voter is not in the quorum set.
    UnknownValidator,
    /// Votes are not sorted by validator, or one is there twice.
    VotesOutOfOrder,
    /// Not all votes are for the same value.
    DifferentValues,
    /// The signature is not this validator's, or not of this vote on this network.
    BadSignature,
    /// The votes are not enough for the quorum set.
    NoQuorum,
    /// The validators agreed on a kind of value that is not supported.
    UnsupportedValue,
    /// Not the transaction set the validators agreed on.
    WrongTransactionSet,
    /// The ledger the validators agreed on was not built on the last one here.
    WrongCheckpoint,
}

/// Checks the guest's input. Only if all of it holds is there a journal.
pub fn check(input: &[u8]) -> Result<Journal, Error> {
    let evidence = Evidence::decode(input)?;
    let known = [PUBLIC, TESTNET].map(|passphrase| sha256(passphrase.as_bytes()));
    if !known.contains(&evidence.network_id) {
        return Err(Error::UnknownNetwork);
    }
    let chain = check_chain(&evidence.ledgers)?;
    let quorum_set_hash = check_consensus(&evidence, &chain)?;
    Ok(Journal {
        network_id: evidence.network_id,
        quorum_set_hash,
        checkpoint_id: chain.last_hash,
        start_ledger: chain.first,
        end_ledger: chain.last,
    })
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
