//! The journal format, against bytes that another implementation wrote for real trades
//! (`test-data/*/prices.json`, by `scripts/check-prices.mjs`).

use price_journal::{JournalError, PriceJournal};
use serde_json::Value;
use sha2::{Digest, Sha256};
use stellar_xdr::{AccountId, PublicKey, Uint256};

/// The 48 bytes of "native" or "CODE:ISSUER".
fn asset(name: &str) -> [u8; 48] {
    let mut id = [0; 48];
    if let Some((code, issuer)) = name.split_once(':') {
        let AccountId(PublicKey::PublicKeyTypeEd25519(Uint256(key))) = issuer.parse().unwrap();
        id[3] = if code.len() <= 4 { 1 } else { 2 };
        id[4..4 + code.len()].copy_from_slice(code.as_bytes());
        id[16..].copy_from_slice(&key);
    }
    id
}

/// A journal in `test-data/`: its fields, its bytes and their digest.
fn example(network: &str) -> (PriceJournal, Vec<u8>, Vec<u8>) {
    let path = format!(
        "{}/../../test-data/{network}/prices.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let json: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let bytes = |field: &str| hex::decode(json[field].as_str().unwrap()).unwrap();
    let hash = |field: &str| <[u8; 32]>::try_from(bytes(field)).unwrap();
    let small = |field: &str| u32::try_from(json[field].as_u64().unwrap()).unwrap();
    let large = |field: &str| json[field].as_str().unwrap().parse::<u128>().unwrap();
    assert_eq!(json["schema_version"], PriceJournal::VERSION);
    assert_eq!(json["decimals"], PriceJournal::DECIMALS);
    let journal = PriceJournal {
        network_id: hash("network_id"),
        quorum_set_hash: hash("quorum_set_hash"),
        checkpoint_id: hash("checkpoint_id"),
        start_ledger: small("start_ledger"),
        end_ledger: small("end_ledger"),
        base: asset(json["base"].as_str().unwrap()),
        quote: asset(json["quote"].as_str().unwrap()),
        twap_start_ms: large("twap_start_ms").try_into().unwrap(),
        twap_end_ms: large("twap_end_ms").try_into().unwrap(),
        trade_count: small("trade_count"),
        base_volume: large("base_volume"),
        quote_volume: large("quote_volume"),
        twap: large("twap"),
        vwap: large("vwap"),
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

#[test]
fn has_the_documented_digest() {
    for network in ["testnet", "pubnet"] {
        let (journal, _, digest) = example(network);
        assert_eq!(Sha256::digest(journal.encode()).to_vec(), digest);
    }
}

#[test]
fn keeps_every_field_in_its_documented_place() {
    let journal = PriceJournal {
        network_id: [1; 32],
        quorum_set_hash: [2; 32],
        checkpoint_id: [3; 32],
        start_ledger: 0x0404_0404,
        end_ledger: 0x0505_0505,
        base: [6; 48],
        quote: [7; 48],
        twap_start_ms: 0x0808_0808_0808_0808,
        twap_end_ms: 0x0909_0909_0909_0909,
        trade_count: 0x0a0a_0a0a,
        base_volume: u128::from_be_bytes([11; 16]),
        quote_volume: u128::from_be_bytes([12; 16]),
        twap: u128::from_be_bytes([13; 16]),
        vwap: u128::from_be_bytes([14; 16]),
    };
    let mut expected = [0; PriceJournal::LENGTH];
    expected[..4].copy_from_slice(&[0, 0, 0, 2]);
    expected[288..].copy_from_slice(&[0, 0, 0, 14]);
    let places = [
        (1, 4..36),
        (2, 36..68),
        (3, 68..100),
        (4, 100..104),
        (5, 104..108),
        (6, 108..156),
        (7, 156..204),
        (8, 204..212),
        (9, 212..220),
        (10, 220..224),
        (11, 224..240),
        (12, 240..256),
        (13, 256..272),
        (14, 272..288),
    ];
    for (number, place) in places {
        expected[place].fill(number);
    }
    assert_eq!(hex::encode(journal.encode()), hex::encode(expected));
}

/// The smallest and the largest value of every field.
fn limits() -> [PriceJournal; 2] {
    [(0, 0, 0, 0), (0xff, u32::MAX, u64::MAX, u128::MAX)].map(|(byte, small, time, large)| {
        PriceJournal {
            network_id: [byte; 32],
            quorum_set_hash: [byte; 32],
            checkpoint_id: [byte; 32],
            start_ledger: small,
            end_ledger: small,
            base: [byte; 48],
            quote: [byte; 48],
            twap_start_ms: time,
            twap_end_ms: time,
            trade_count: small,
            base_volume: large,
            quote_volume: large,
            twap: large,
            vwap: large,
        }
    })
}

#[test]
fn decodes_what_it_encodes() {
    let real = ["testnet", "pubnet"].map(|network| example(network).0);
    for journal in real.into_iter().chain(limits()) {
        assert_eq!(PriceJournal::decode(&journal.encode()), Ok(journal));
    }
}

#[test]
fn refuses_bytes_that_are_missing_or_left_over() {
    let (_, bytes, _) = example("pubnet");
    for length in 0..bytes.len() {
        let cut = PriceJournal::decode(&bytes[..length]);
        assert_eq!(cut, Err(JournalError::Length), "{length} bytes");
    }
    let longer = [&bytes[..], &[0]].concat();
    assert_eq!(PriceJournal::decode(&longer), Err(JournalError::Length));
}

#[test]
fn refuses_another_version() {
    let (_, mut bytes, _) = example("pubnet");
    for version in [0, 1, 3] {
        bytes[3] = version;
        let decoded = PriceJournal::decode(&bytes);
        assert_eq!(decoded, Err(JournalError::Version), "version {version}");
    }
}

#[test]
fn is_never_taken_for_a_journal_of_version_1() {
    let old = ledger_vm_core::Journal {
        network_id: [1; 32],
        quorum_set_hash: [2; 32],
        checkpoint_id: [3; 32],
        start_ledger: 4,
        end_ledger: 5,
    };
    let decoded = PriceJournal::decode(&old.encode());
    assert_eq!(decoded, Err(JournalError::Version));
    let (_, new, _) = example("pubnet");
    assert!(ledger_vm_core::Journal::decode(&new).is_err());
    // Not even if somebody cuts it to the old length.
    assert!(ledger_vm_core::Journal::decode(&new[..108]).is_err());
}

#[test]
fn refuses_prices_with_other_decimals() {
    let (_, mut bytes, _) = example("pubnet");
    for decimals in [0, 7, 13, 15] {
        bytes[291] = decimals;
        let decoded = PriceJournal::decode(&bytes);
        assert_eq!(decoded, Err(JournalError::Decimals), "{decimals} decimals");
    }
}
