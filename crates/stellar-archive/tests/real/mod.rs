//! The real ledgers in `test-data/`.

use std::{fs, path::PathBuf};

use serde_json::Value;
use stellar_archive::{evidence, Archive};

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .find(|folder| folder.join("test-data").is_dir())
        .expect("inside the repository")
        .to_owned()
}

fn json(path: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(repository().join(path)).unwrap()).unwrap()
}

/// The guest's input for the ledgers of `network` ("testnet" or "pubnet"), and the
/// journal it must give, which another implementation computed.
pub fn ledgers(network: &str) -> (Vec<u8>, Vec<u8>) {
    let passphrase = match network {
        "testnet" => stellar_auth::TESTNET,
        _ => stellar_auth::PUBLIC,
    };
    let expected = json(&format!("test-data/{network}/journal.json"));
    let ledger = |field: &str| u32::try_from(expected[field].as_u64().unwrap()).unwrap();
    let input = evidence(
        passphrase,
        &serde_json::from_value(json(&format!("quorum-sets/{network}.json"))).unwrap(),
        &Archive::open(&repository().join("test-data").join(network)).unwrap(),
        ledger("start_ledger")..=ledger("end_ledger"),
    )
    .unwrap();
    let journal = hex::decode(expected["journal"].as_str().unwrap()).unwrap();
    (input, journal)
}
