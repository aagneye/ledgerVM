//! Checks a LedgerVM proof file, and prints the settings for a contract that accepts such
//! proofs. It needs no keys, no network and no Docker, and it cannot make a proof.

use std::fs;

use anyhow::{anyhow, bail, Context, Result};
use price_journal::PriceJournal;
use proof_artifact::{Artifact, Stark};
use serde_json::Value;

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

/// Not the error's own text: it repeats names from the file, and a file could use that to clear
/// the terminal and write "VALID" there itself.
fn not_a_proof(error: serde_json::Error) -> anyhow::Error {
    let (line, column) = (error.line(), error.column());
    anyhow!("not a LedgerVM proof file (line {line}, column {column})")
}

/// What a proved journal says about Stellar, with the name of the network. Nothing, if it is the
/// journal of our first guest, which only hashes its input.
fn stellar_data(journal: &[u8]) -> Result<Option<(&'static str, PriceJournal)>> {
    let Ok(prices) = PriceJournal::decode(journal) else {
        return Ok(None);
    };
    let network = prices::trusted_network(&prices)
        .context("REFUSED: signed by validators that this project does not trust")?;
    Ok(Some((network, prices)))
}

fn verify(path: &str) -> Result<()> {
    let file = fs::read_to_string(path).with_context(|| format!("cannot read {path}"))?;
    let fields: Value = serde_json::from_str(&file).map_err(not_a_proof)?;
    // Only a STARK proof has a receipt.
    let (kind, image_id, name, journal) = if fields.get("receipt").is_none() {
        let proof: Artifact = serde_json::from_str(&file).map_err(not_a_proof)?;
        let (image_id, name) = guest(proof.image_id)?;
        proof.verify(image_id).context("REFUSED")?;
        let seal = hex::encode(proof.selector);
        let kind = format!("a real Groth16 proof, seal 0x{seal}");
        (kind, image_id, name, proof.journal)
    } else {
        let stark: Stark = serde_json::from_str(&file).map_err(not_a_proof)?;
        let (image_id, name) = guest(stark.image_id)?;
        let receipt = stark.verify(image_id).context("REFUSED")?;
        let kind = "a real STARK proof, which no contract can check".to_owned();
        (kind, image_id, name, receipt.journal.bytes)
    };
    let prices = stellar_data(&journal)?;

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Anyone can make a real proof about ledgers that invented validators signed.
    #[test]
    fn refuses_a_journal_from_unknown_validators() {
        let file: Value =
            serde_json::from_str(include_str!("../../test-data/testnet/prices.json")).unwrap();
        let journal = hex::decode(file["journal"].as_str().unwrap()).unwrap();
        let (network, prices) = stellar_data(&journal).unwrap().unwrap();
        assert_eq!(network, "testnet");

        let mut others = prices;
        others.quorum_set_hash[0] ^= 1;
        let refused = stellar_data(&others.encode()).unwrap_err();
        assert!(refused.to_string().contains("REFUSED"), "{refused}");
        assert!(stellar_data(&[0; 32]).unwrap().is_none());
    }
}
