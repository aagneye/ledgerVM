//! Makes one Groth16 proof, checks it, and writes it to a folder.
//!
//! `host prove <dir>`  writes `receipt.json` and `proof.json` into `<dir>`.
//! `host verify <dir>` checks `receipt.json` on any machine, without proving.

use std::{fs, path::Path, time::Instant};

use anyhow::{bail, ensure, Context, Result};
use methods::{CHECK_ELF, CHECK_ID};
use risc0_zkvm::{
    default_prover,
    sha::{Digest, Impl, Sha256},
    ExecutorEnv, InnerReceipt, ProverOpts, Receipt,
};

/// Selector of the RISC Zero 3.2.0 Groth16 verifier.
const SELECTOR: [u8; 4] = [0x2f, 0x34, 0xb7, 0x62];
/// Selector of the 3.1.0 verifier, which accepts forged receipts.
const OLD_SELECTOR: [u8; 4] = [0xe7, 0x1e, 0x66, 0x20];

const INPUT: &[u8] = b"LedgerVM proof check";

fn sha256(bytes: &[u8]) -> Vec<u8> {
    Impl::hash_bytes(bytes).as_bytes().to_vec()
}

/// The checks every receipt must pass. Returns the seal as a contract receives
/// it: the 4-byte selector followed by the proof.
fn check(receipt: &Receipt, image_id: Digest) -> Result<Vec<u8>> {
    let InnerReceipt::Groth16(groth16) = &receipt.inner else {
        bail!("not a Groth16 receipt");
    };
    let selector = &groth16.verifier_parameters.as_bytes()[..4];
    ensure!(selector != OLD_SELECTOR, "seal has the old, unsafe selector 0xe71e6620");
    ensure!(selector == SELECTOR, "unexpected selector 0x{}", hex::encode(selector));

    receipt.verify(image_id).context("the proof does not verify")?;
    ensure!(receipt.journal.bytes == sha256(INPUT), "the journal is not the expected digest");

    // A check that cannot fail proves nothing, so break the receipt twice.
    let mut wrong_journal = receipt.clone();
    wrong_journal.journal.bytes[0] ^= 1;
    ensure!(wrong_journal.verify(image_id).is_err(), "a changed journal was accepted");
    let mut wrong_seal = receipt.clone();
    if let InnerReceipt::Groth16(inner) = &mut wrong_seal.inner {
        inner.seal[0] ^= 1;
    }
    ensure!(wrong_seal.verify(image_id).is_err(), "a changed seal was accepted");

    let mut seal = selector.to_vec();
    seal.extend_from_slice(&groth16.seal);
    Ok(seal)
}

fn prove(dir: &Path) -> Result<()> {
    let env = ExecutorEnv::builder().write(&INPUT.to_vec())?.build()?;
    let started = Instant::now();
    let proved = default_prover().prove_with_opts(env, CHECK_ELF, &ProverOpts::groth16())?;
    let seconds = started.elapsed().as_secs();

    let image_id = Digest::from(CHECK_ID);
    let seal = check(&proved.receipt, image_id)?;
    let journal = &proved.receipt.journal.bytes;
    let summary = serde_json::json!({
        "risc0_version": "3.2.0",
        "image_id": hex::encode(image_id.as_bytes()),
        "selector": hex::encode(&seal[..4]),
        "seal": hex::encode(&seal),
        "journal": hex::encode(journal),
        "journal_digest": hex::encode(sha256(journal)),
        "proving_seconds": seconds,
        "user_cycles": proved.stats.user_cycles,
        "total_cycles": proved.stats.total_cycles,
        "segments": proved.stats.segments,
        "guest_binary_bytes": CHECK_ELF.len(),
    });

    fs::create_dir_all(dir)?;
    fs::write(dir.join("receipt.json"), serde_json::to_vec(&proved.receipt)?)?;
    fs::write(dir.join("proof.json"), serde_json::to_string_pretty(&summary)? + "\n")?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    println!("PASS: real Groth16 proof, verified, and both changed copies were rejected");
    Ok(())
}

/// Checks a proof made elsewhere. Two separate questions: is it valid for the
/// image ID written next to it, and does this machine build that same guest?
fn verify(dir: &Path) -> Result<()> {
    let receipt: Receipt = serde_json::from_slice(&fs::read(dir.join("receipt.json"))?)?;
    let summary: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("proof.json"))?)?;
    let recorded = summary["image_id"].as_str().context("proof.json has no image_id")?;
    let image_id = Digest::try_from(hex::decode(recorded)?.as_slice())?;

    let seal = check(&receipt, image_id)?;
    println!("PASS: the proof is valid for image ID {recorded}");
    println!("seal starts with 0x{}", hex::encode(&seal[..4]));

    let local = hex::encode(Digest::from(CHECK_ID).as_bytes());
    if local == recorded {
        println!("this machine built the same guest (same image ID)");
    } else {
        println!("this machine built a different guest: {local}");
        println!("guest builds only match across machines when built in Docker");
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["prove", dir] => prove(Path::new(dir)),
        ["verify", dir] => verify(Path::new(dir)),
        _ => bail!("usage: host <prove|verify> <dir>"),
    }
}
