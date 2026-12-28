//! The journal format, against bytes that another implementation wrote for two real
//! slices of ledgers (`test-data/*/journal.json`).

use ledger_vm_core::{Journal, JournalError};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// A journal in `test-data/`: its fields, its bytes and their digest.
fn example(network: &str) -> (Journal, Vec<u8>, Vec<u8>) {
    let path = format!(
        "{}/../../test-data/{network}/journal.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let json: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let bytes = |field: &str| hex::decode(json[field].as_str().unwrap()).unwrap();
    let hash = |field: &str| <[u8; 32]>::try_from(bytes(field)).unwrap();
    let ledger = |field: &str| u32::try_from(json[field].as_u64().unwrap()).unwrap();
    assert_eq!(json["schema_version"], Journal::VERSION);
    let journal = Journal {
        network_id: hash("network_id"),
        quorum_set_hash: hash("quorum_set_hash"),
        checkpoint_id: hash("checkpoint_id"),
        start_ledger: ledger("start_ledger"),
        end_ledger: ledger("end_ledger"),
    };
    (journal, bytes("journal"), bytes("journal_digest"))
}

#[test]
fn encodes_to_the_documented_bytes() {
    for network in ["testnet", "pubnet"] {
        let (journal, bytes, _) = example(network);
        assert_eq!(hex::encode(journal.encode()), hex::encode(bytes));
    }
}

/// `contracts/consumer_twap/tests/journal.rs` checks that a contract gets the same.
#[test]
fn has_the_documented_digest() {
    for network in ["testnet", "pubnet"] {
        let (journal, _, digest) = example(network);
        assert_eq!(Sha256::digest(journal.encode()).to_vec(), digest);
    }
}

#[test]
fn decodes_what_it_encodes() {
    for network in ["testnet", "pubnet"] {
        let (journal, bytes, _) = example(network);
        assert_eq!(Journal::decode(&bytes), Ok(journal));
    }
}

#[test]
fn refuses_bytes_that_are_missing_or_left_over() {
    let (_, bytes, _) = example("testnet");
    let longer = [&bytes[..], &[0]].concat();
    for wrong in [&[][..], &bytes[..bytes.len() - 1], &longer] {
        assert_eq!(Journal::decode(wrong), Err(JournalError::Length));
    }
}

#[test]
fn refuses_another_version() {
    let (_, mut bytes, _) = example("testnet");
    for version in [0, Journal::VERSION as u8 + 1] {
        bytes[3] = version;
        assert_eq!(Journal::decode(&bytes), Err(JournalError::Version));
    }
}
