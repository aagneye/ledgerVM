//! Checks a LedgerVM proof file. It needs no keys, no network and no Docker,
//! and it cannot make a proof.

use std::fs;

use anyhow::{bail, Context, Result};
use proof_artifact::Artifact;

/// The image ID of the guest in this repository.
const GUEST: &str = include_str!("../../methods/IMAGE_ID");

fn verify(path: &str) -> Result<()> {
    let file = fs::read_to_string(path).with_context(|| format!("cannot read {path}"))?;
    let proof: Artifact = serde_json::from_str(&file).context("not a LedgerVM proof file")?;
    let mut guest = [0; 32];
    hex::decode_to_slice(GUEST.trim(), &mut guest)?;
    proof.verify(guest).context("REFUSED")?;

    println!("VALID");
    println!(
        "proof         a real Groth16 proof, seal 0x{}",
        hex::encode(proof.selector)
    );
    println!("guest         {} (methods/IMAGE_ID)", GUEST.trim());
    println!("journal       {}", hex::encode(&proof.journal));
    println!("Stellar data  none: this guest only hashes its input");
    println!("on chain      not checked by this command");
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["verify", path] => verify(path),
        _ => bail!("usage: ledgervm verify <proof.json>"),
    }
}
