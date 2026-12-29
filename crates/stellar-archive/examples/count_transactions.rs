//! A calculation of your own on ledgers that validators signed: how many transactions
//! succeeded? Run it with:
//!
//! ```text
//! cargo run -p stellar-archive --example count_transactions
//! ```
//!
//! This makes no proof. For one, `count` goes into a guest of its own, next to
//! `methods/price-guest`: `docs/architecture.md` has the steps.

use std::path::Path;

use anyhow::{anyhow, Result};
use ledger_vm_core::Journal;
use stellar_archive::Archive;
use stellar_auth::Evidence;
use stellar_xdr::{Limits, ReadXdr, TransactionResultResult, TransactionResultSet};

/// The part for the guest. It needs no file and no network, and it trusts nobody.
fn count(input: &[u8]) -> Result<(Journal, usize)> {
    // First check everything. Until this line, all of `input` may be a lie.
    let checked = stellar_auth::check(input).map_err(|refused| anyhow!("{refused:?}"))?;

    // Then read the same bytes again. Now they are Stellar's.
    let evidence = Evidence::decode(input).map_err(|refused| anyhow!("{refused:?}"))?;
    let mut succeeded = 0;
    for ledger in &evidence.ledgers {
        let transactions = TransactionResultSet::from_xdr(&ledger.results, Limits::none())?;
        let results = transactions.results.iter();
        succeeded += results
            .filter(|transaction| {
                matches!(
                    transaction.result.result,
                    TransactionResultResult::TxSuccess(_)
                        | TransactionResultResult::TxFeeBumpInnerSuccess(_)
                )
            })
            .count();
    }

    // Publish both. Without the first, nobody can see which ledgers and whose signatures.
    Ok((checked, succeeded))
}

fn main() -> Result<()> {
    let repository = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let quorum_set = std::fs::read_to_string(repository.join("quorum-sets/testnet.json"))?;
    let mut input = stellar_archive::evidence(
        stellar_auth::TESTNET,
        &serde_json::from_str(&quorum_set)?,
        &Archive::open(&repository.join("test-data/testnet"))?,
        6473657..=6473660,
    )?;

    let (ledgers, succeeded) = count(&input)?;
    println!(
        "ledgers {} to {}: {succeeded} transactions succeeded",
        ledgers.start_ledger, ledgers.end_ledger
    );
    // Whoever reads the result compares this with validators they trust.
    println!("signed under {}", hex::encode(ledgers.quorum_set_hash));

    // One changed bit in the last result, and there is no answer.
    *input.last_mut().unwrap() ^= 1;
    println!("with one bit changed: {}", count(&input).unwrap_err());
    Ok(())
}
