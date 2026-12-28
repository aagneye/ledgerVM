//! The format of archive files, once unpacked: XDR records, each behind a 4-byte mark.

use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{ensure, Context, Result};
use stellar_xdr::{
    GeneralizedTransactionSet, LedgerHeader, LedgerHeaderHistoryEntry, Limits, ReadXdr,
    ScpEnvelope, ScpHistoryEntry, TransactionHistoryEntry, TransactionHistoryEntryExt,
    TransactionHistoryResultEntry, TransactionResultSet,
};

/// Set in every mark: the record is not continued in another one.
const WHOLE_RECORD: u32 = 1 << 31;

/// The kinds of file in an archive, by the names it gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ledger,
    Results,
    Transactions,
    Scp,
}

/// Splits a file into its records, without their marks.
pub fn records(mut file: &[u8]) -> Result<Vec<&[u8]>> {
    let mut records = Vec::new();
    while !file.is_empty() {
        let (mark, rest) = file
            .split_first_chunk()
            .context("the file ends inside a record mark")?;
        let mark = u32::from_be_bytes(*mark);
        ensure!(mark & WHOLE_RECORD != 0, "a record is split in pieces");
        let (record, rest) = rest
            .split_at_checked((mark & !WHOLE_RECORD) as usize)
            .context("the file ends inside a record")?;
        records.push(record);
        file = rest;
    }
    Ok(records)
}

/// The ledger a record is about.
pub fn ledger_of(kind: Kind, record: &[u8]) -> Result<u32> {
    Ok(match kind {
        Kind::Ledger => read::<LedgerHeaderHistoryEntry>(record)?.header.ledger_seq,
        Kind::Results => read::<TransactionHistoryResultEntry>(record)?.ledger_seq,
        Kind::Transactions => read::<TransactionHistoryEntry>(record)?.ledger_seq,
        Kind::Scp => {
            let ScpHistoryEntry::V0(entry) = read(record)?;
            entry.ledger_messages.ledger_seq
        }
    })
}

/// Decodes a whole record.
fn read<T: ReadXdr>(record: &[u8]) -> Result<T> {
    let limits = Limits {
        depth: 500,
        len: record.len(),
    };
    Ok(T::from_xdr(record, limits)?)
}

/// What a set of archive files says, by ledger number.
pub struct Archive {
    pub headers: BTreeMap<u32, LedgerHeader>,
    pub results: BTreeMap<u32, TransactionResultSet>,
    pub tx_sets: BTreeMap<u32, GeneralizedTransactionSet>,
    pub envelopes: BTreeMap<u32, Vec<ScpEnvelope>>,
}

impl Archive {
    /// Reads `ledger.xdr`, `results.xdr`, `transactions.xdr` and `scp.xdr` in `folder`.
    pub fn open(folder: &Path) -> Result<Self> {
        let file = |name| {
            let path = folder.join(name);
            fs::read(&path).with_context(|| format!("cannot read {}", path.display()))
        };
        let headers = entries(&file("ledger.xdr")?, |entry: LedgerHeaderHistoryEntry| {
            Some((entry.header.ledger_seq, entry.header))
        })?;
        let results = entries(
            &file("results.xdr")?,
            |entry: TransactionHistoryResultEntry| Some((entry.ledger_seq, entry.tx_result_set)),
        )?;
        let tx_sets = entries(
            &file("transactions.xdr")?,
            |entry: TransactionHistoryEntry| match entry.ext {
                TransactionHistoryEntryExt::V1(tx_set) => Some((entry.ledger_seq, tx_set)),
                // From before protocol 20.
                TransactionHistoryEntryExt::V0 => None,
            },
        )?;
        let envelopes = entries(&file("scp.xdr")?, |ScpHistoryEntry::V0(entry)| {
            let messages = entry.ledger_messages;
            Some((messages.ledger_seq, messages.messages.into()))
        })?;
        Ok(Self {
            headers,
            results,
            tx_sets,
            envelopes,
        })
    }
}

/// Decodes every record in a file, and keeps what `pick` picks from it.
fn entries<T: ReadXdr, V>(
    file: &[u8],
    pick: impl Fn(T) -> Option<(u32, V)>,
) -> Result<BTreeMap<u32, V>> {
    let mut entries = BTreeMap::new();
    for record in records(file)? {
        entries.extend(pick(read(record)?));
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellar_xdr::{LedgerScpMessages, ScpHistoryEntryV0, WriteXdr};

    /// `content` as an archive stores it: the top bit of the mark is always set.
    fn marked(content: &[u8]) -> Vec<u8> {
        let mark = 0x8000_0000 | content.len() as u32;
        [&mark.to_be_bytes(), content].concat()
    }

    #[test]
    fn splits_a_file_into_its_records() {
        let file = [marked(b"abcd"), marked(b""), marked(b"efghijkl")].concat();
        assert_eq!(
            records(&file).unwrap(),
            [&b"abcd"[..], &b""[..], &b"efghijkl"[..]]
        );
        assert!(records(&[]).unwrap().is_empty());
    }

    #[test]
    fn refuses_a_file_that_ends_inside_a_record() {
        let file = marked(b"abcd");
        assert!(records(&file[..7]).is_err());
        assert!(records(&file[..3]).is_err());
    }

    #[test]
    fn refuses_a_mark_without_its_top_bit() {
        assert!(records(&[0, 0, 0, 4, 1, 2, 3, 4]).is_err());
    }

    #[test]
    fn knows_the_ledger_of_every_kind_of_record() {
        let mut header = LedgerHeaderHistoryEntry::default();
        header.header.ledger_seq = 7;
        let results = TransactionHistoryResultEntry {
            ledger_seq: 8,
            ..Default::default()
        };
        let transactions = TransactionHistoryEntry {
            ledger_seq: 9,
            ..Default::default()
        };
        let scp = ScpHistoryEntry::V0(ScpHistoryEntryV0 {
            ledger_messages: LedgerScpMessages {
                ledger_seq: 10,
                ..Default::default()
            },
            ..Default::default()
        });
        let all = [
            (Kind::Ledger, header.to_xdr(Limits::none())),
            (Kind::Results, results.to_xdr(Limits::none())),
            (Kind::Transactions, transactions.to_xdr(Limits::none())),
            (Kind::Scp, scp.to_xdr(Limits::none())),
        ];
        let ledgers = all.map(|(kind, record)| ledger_of(kind, &record.unwrap()).unwrap());
        assert_eq!(ledgers, [7, 8, 9, 10]);
    }

    #[test]
    fn refuses_a_record_of_another_kind() {
        let results = TransactionHistoryResultEntry::default();
        let record = results.to_xdr(Limits::none()).unwrap();
        assert!(ledger_of(Kind::Ledger, &record).is_err());
    }
}
