//! Runs the price guest in the RISC Zero executor, on the same cases as the library it
//! uses (`crates/sdex-prices/tests/prices.rs`). No proof is made.

use ledger_vm_host::{check_ledgers, check_prices, price_image_id};
use sdex_prices::Request;

#[path = "../../crates/sdex-prices/tests/cases/mod.rs"]
mod cases;

/// Runs every fourth case, so that four tests can share them.
fn run_cases(from: usize) {
    for case in cases::all().into_iter().skip(from).step_by(4) {
        let result = check_prices(&case.input);
        match case.outcome {
            Ok(expected) => {
                let (journal, cycles) = result.unwrap();
                assert_eq!(journal, expected, "{}", case.name);
                println!("price     {}: {cycles} cycles", case.name);
            }
            Err(refusal) => {
                let error = format!("{:#}", result.unwrap_err());
                let expected = format!("no price: {refusal:?}");
                assert!(error.contains(&expected), "{}: {error}", case.name);
                println!("no price  {}: {refusal:?}", case.name);
            }
        }
    }
}

#[test]
fn gives_every_case_its_outcome_1() {
    run_cases(0);
}

#[test]
fn gives_every_case_its_outcome_2() {
    run_cases(1);
}

#[test]
fn gives_every_case_its_outcome_3() {
    run_cases(2);
}

#[test]
fn gives_every_case_its_outcome_4() {
    run_cases(3);
}

#[test]
fn publishes_the_expected_bytes_for_real_ledgers() {
    for network in ["testnet", "pubnet"] {
        let market = cases::market(network);
        let (journal, cycles) = check_prices(&market.input).unwrap();
        println!("{network}: {} bytes, {cycles} cycles", market.input.len());
        assert_eq!(hex::encode(journal.encode()), hex::encode(market.journal));
    }
}

#[test]
fn says_the_same_about_the_ledgers_as_the_older_guest() {
    let input = cases::market("testnet").input;
    let (new, _) = check_prices(&input).unwrap();
    let (old, _) = check_ledgers(Request::decode(&input).unwrap().evidence).unwrap();
    assert_eq!(new.encode()[4..108], old.encode()[4..]);
    // But neither can be taken for the other: the version comes first.
    assert!(ledger_vm_core::Journal::decode(&new.encode()).is_err());
    assert!(price_journal::PriceJournal::decode(&old.encode()).is_err());
}

#[test]
fn has_the_documented_image_id() {
    let documented = include_str!("../../methods/price-guest/IMAGE_ID");
    assert_eq!(price_image_id(), documented.trim());
}
