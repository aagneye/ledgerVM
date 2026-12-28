//! Checks a LedgerVM proof file, and prints the settings for a contract that accepts such
//! proofs. It needs no keys, no network and no Docker, and it cannot make a proof.

use std::fs;

use anyhow::{anyhow, bail, Context, Result};
use price_journal::PriceJournal;
use proof_artifact::{Artifact, Stark};

mod prices;

/// The guests in this repository whose proofs count, and the file that records each image ID.
const GUESTS: [(&str, &str); 2] = [
    ("methods/IMAGE_ID", include_str!("../../methods/IMAGE_ID")),
    (
        "methods/price-guest/IMAGE_ID",
        include_str!("../../methods/price-guest/IMAGE_ID"),
    ),
];

/// Which of our guests a file says it is about. The proof then has to show it.
fn guest(claimed: [u8; 32]) -> Result<([u8; 32], &'static str)> {
    for (name, recorded) in GUESTS {
        let mut image_id = [0; 32];
        hex::decode_to_slice(recorded.trim(), &mut image_id)?;
        if image_id == claimed {
            return Ok((image_id, name));
        }
    }
    bail!("REFUSED: a proof of another program");
}

fn verify(path: &str) -> Result<()> {
    let file = fs::read_to_string(path).with_context(|| format!("cannot read {path}"))?;
    let (kind, image_id, name, journal) = if let Ok(proof) = serde_json::from_str::<Artifact>(&file)
    {
        let (image_id, name) = guest(proof.image_id)?;
        proof.verify(image_id).context("REFUSED")?;
        let seal = hex::encode(proof.selector);
        let kind = format!("a real Groth16 proof, seal 0x{seal}");
        (kind, image_id, name, proof.journal)
    } else {
        // Not the error's own text: it repeats names from the file, and a file could use that to
        // clear the terminal and write "VALID" there itself.
        let stark: Stark = serde_json::from_str(&file).map_err(|error| {
            let (line, column) = (error.line(), error.column());
            anyhow!("not a LedgerVM proof file (line {line}, column {column})")
        })?;
        let (image_id, name) = guest(stark.image_id)?;
        let receipt = stark.verify(image_id).context("REFUSED")?;
        let kind = "a real STARK proof, which no contract can check".to_owned();
        (kind, image_id, name, receipt.journal.bytes)
    };
    let prices = match PriceJournal::decode(&journal) {
        Ok(prices) => {
            let network = prices::trusted_network(&prices)
                .context("REFUSED: signed by validators that this project does not trust")?;
            Some((network, prices))
        }
        Err(_) => None,
    };

    println!("VALID");
    println!("proof         {kind}");
    println!("guest         {} ({name})", hex::encode(image_id));
    println!("journal       {}", hex::encode(&journal));
    match prices {
        Some((network, prices)) => prices::print(network, &prices),
        None => println!("Stellar data  none: this guest only hashes its input"),
    }
    println!("on chain      not checked by this command");
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["verify", path] => verify(path),
        ["settings", network, base, quote] => {
            let image_id = GUESTS[1].1.trim();
            println!("{}", prices::settings(image_id, network, base, quote)?);
            Ok(())
        }
        _ => bail!(
            "usage: ledgervm verify <proof.json>\n       ledgervm settings <testnet|pubnet> <base> <quote>"
        ),
    }
}
