//! Makes the price guest's input from the files of a history archive.

use std::{fs, ops::RangeInclusive, path::Path};

use anyhow::{anyhow, bail, Context, Result};
use sdex_prices::{asset, Request};
use stellar_archive::{evidence, Archive};

/// The input that asks for the price of `base` in `quote` over these ledgers. `network` is
/// "testnet" or "pubnet", and `folder` holds the archive's files. Nothing here is trusted: the
/// guest checks all of it.
pub fn price_input(
    network: &str,
    folder: &Path,
    ledgers: RangeInclusive<u32>,
    base: &str,
    quote: &str,
) -> Result<Vec<u8>> {
    let passphrase = match network {
        "testnet" => stellar_auth::TESTNET,
        "pubnet" => stellar_auth::PUBLIC,
        _ => bail!("unknown network: {network}"),
    };
    let quorum_set = fs::read_to_string(format!("quorum-sets/{network}.json"))
        .context("run this in the repository's top folder")?;
    let evidence = evidence(
        passphrase,
        &serde_json::from_str(&quorum_set)?,
        &Archive::open(folder)?,
        ledgers,
    )?;
    let name = |name: &str| asset(name).map_err(|_| anyhow!("{name} is not an asset"));
    let request = Request {
        base: name(base)?,
        quote: name(quote)?,
        evidence: &evidence,
    };
    Ok(request.encode())
}
