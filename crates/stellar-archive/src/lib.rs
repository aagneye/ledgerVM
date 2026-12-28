//! Reads the files of a Stellar history archive and picks out the evidence the
//! guest needs. Nothing here has to be trusted: the guest checks all of it again.

mod evidence;
mod files;

pub use evidence::evidence;
pub use files::{ledger_of, records, Archive, Kind};
