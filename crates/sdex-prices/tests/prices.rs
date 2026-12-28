//! From the guest's input to its journal, with real and with invented ledgers.

mod cases;

use price_journal::PriceJournal;
use sdex_prices::{check, trades, Request};

#[test]
fn gives_every_case_its_outcome() {
    for case in cases::all() {
        assert_eq!(check(&case.input), case.outcome, "{}", case.name);
    }
}

#[test]
fn publishes_the_expected_bytes() {
    for network in ["testnet", "pubnet"] {
        let market = cases::market(network);
        let journal = check(&market.input).unwrap().encode();
        assert_eq!(hex::encode(journal), hex::encode(market.journal));
    }
}

#[test]
fn finds_the_trades_that_horizon_lists() {
    for network in ["testnet", "pubnet"] {
        let market = cases::market(network);
        let request = Request::decode(&market.input).unwrap();
        let (_, ledgers) = trades(&request).unwrap();
        assert_eq!(ledgers.len(), 4);
        let found: Vec<_> = ledgers
            .iter()
            .flat_map(|ledger| ledger.trades.iter().map(|trade| (ledger.ledger, *trade)))
            .collect();
        assert_eq!(found, market.trades);
    }
}

#[test]
fn names_the_validators_who_signed() {
    // Invented validators can sign invented prices, and nothing is wrong with that but
    // their names. Whoever uses a journal has to know whose signatures they trust.
    let real = PriceJournal::decode(&cases::market("testnet").journal).unwrap();
    let cases = cases::all();
    let journals = cases.iter().filter_map(|case| check(&case.input).ok());
    let invented: Vec<_> = journals
        .filter(|journal| journal.start_ledger < 100)
        .collect();
    assert!(!invented.is_empty());
    for journal in invented {
        assert_eq!(journal.network_id, real.network_id);
        assert_ne!(journal.quorum_set_hash, real.quorum_set_hash);
    }
}

#[test]
fn refuses_a_change_to_any_byte_of_the_pair() {
    // The bytes after it are the older guest's input, which has the same test.
    let mut input = cases::market("testnet").input;
    for at in 0..96 {
        input[at] ^= 1;
        assert!(check(&input).is_err(), "byte {at} can be changed");
        input[at] ^= 1;
    }
}
