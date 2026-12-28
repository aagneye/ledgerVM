//! Runs the price guest on ledgers from a Stellar history archive, without a proof, and
//! prints all there is to know about the run. For the ledgers in `test-data/`:
//!
//! ```bash
//! cargo run --locked -p ledger-vm-host --example prices -- pubnet test-data/pubnet \
//!   66220070 66220073 native USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN
//! ```

use std::{env, fs, path::Path, time::Instant};

use anyhow::{anyhow, bail, Context, Result};
use ledger_vm_host::{check_prices, price_image_id};
use price_journal::PriceJournal;
use sdex_prices::{asset, trades, Request};
use sha2::{Digest, Sha256};
use stellar_archive::{evidence, Archive};
use stellar_auth::Evidence;

const USAGE: &str = "prices <testnet|pubnet> <folder> <first> <last> <base> <quote>";

fn main() -> Result<()> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [network, folder, first, last, base, quote] = &arguments[..] else {
        bail!("usage: {USAGE}");
    };
    let passphrase = match &**network {
        "testnet" => stellar_auth::TESTNET,
        "pubnet" => stellar_auth::PUBLIC,
        _ => bail!("usage: {USAGE}"),
    };
    let quorum_set = fs::read_to_string(format!("quorum-sets/{network}.json"))
        .context("run this in the repository's top folder")?;
    let evidence = evidence(
        passphrase,
        &serde_json::from_str(&quorum_set)?,
        &Archive::open(Path::new(folder))?,
        first.parse()?..=last.parse()?,
    )?;
    let name = |name: &str| asset(name).map_err(|_| anyhow!("{name} is not an asset"));
    let request = Request {
        base: name(base)?,
        quote: name(quote)?,
        evidence: &evidence,
    };
    let input = request.encode();
    println!("input      {} bytes", input.len());
    println!("sha256     {}", hex::encode(Sha256::digest(&input)));

    // The same code outside the zkVM. The guest does not list the trades it found.
    let (checked, ledgers) = trades(&request).map_err(|error| anyhow!("{error:?}"))?;
    println!(
        "ledgers    {} to {}",
        checked.start_ledger, checked.end_ledger
    );
    let signatures = Evidence::decode(&evidence).map_err(|error| anyhow!("{error:?}"))?;
    println!("signatures {}", signatures.envelopes.len());
    println!("trades     ledger-transaction-operation-fill, base, quote, who sold base");
    for ledger in &ledgers {
        for trade in &ledger.trades {
            println!(
                "  {}-{}-{}-{}  {}  {}  {}",
                ledger.ledger,
                trade.transaction,
                trade.operation,
                trade.fill,
                decimal(trade.base_amount.into(), 7),
                decimal(trade.quote_amount.into(), 7),
                if trade.base_sold {
                    "offer or pool"
                } else {
                    "transaction"
                },
            );
        }
    }

    println!("image ID   {}", price_image_id());
    let started = Instant::now();
    let (journal, cycles) = check_prices(&input)?;
    println!("seconds    {:.2}", started.elapsed().as_secs_f64());
    println!("cycles     {cycles}");
    println!("trades     {}", journal.trade_count);
    println!("base       {}", decimal(journal.base_volume, 7));
    println!("quote      {}", decimal(journal.quote_volume, 7));
    println!(
        "TWAP       {}",
        decimal(journal.twap, PriceJournal::DECIMALS)
    );
    println!("  from     {} ms", journal.twap_start_ms);
    println!("  to       {} ms", journal.twap_end_ms);
    println!(
        "VWAP       {}",
        decimal(journal.vwap, PriceJournal::DECIMALS)
    );
    println!("journal    {}", hex::encode(journal.encode()));
    println!(
        "digest     {}",
        hex::encode(Sha256::digest(journal.encode()))
    );
    Ok(())
}

/// A whole number of the smallest unit, written with this many decimals.
fn decimal(number: u128, decimals: u32) -> String {
    let one = 10u128.pow(decimals);
    let width = decimals as usize;
    format!("{}.{:0width$}", number / one, number % one)
}
