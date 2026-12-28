//! Reads the files of a Stellar history archive.

mod files;

pub use files::{ledger_of, records, Archive, Kind};
