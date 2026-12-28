//! Runs the guests, and proves two of them.

use anyhow::{anyhow, Context, Result};
use ledger_vm_core::Journal;
use methods::{
    LEDGER_VM_GUEST_ELF, LEDGER_VM_GUEST_ID, PRICE_GUEST_ELF, PRICE_GUEST_ID, STELLAR_GUEST_ELF,
    STELLAR_GUEST_ID,
};
use price_journal::PriceJournal;
use proof_artifact::Artifact;
use risc0_zkvm::{default_executor, sha::Digest, ExecutorEnv};

mod input;
mod machine;
mod prover;

pub use input::price_input;
pub use prover::{prove_stark, wrap, Guest, SEGMENT_LIMIT_PO2};

/// The guest's image ID, in hex.
pub fn image_id() -> String {
    hex::encode(Digest::from(LEDGER_VM_GUEST_ID).as_bytes())
}

/// Executes the guest on `input` and returns its journal. No proof is made.
pub fn execute(input: &[u8]) -> Result<Vec<u8>> {
    let env = ExecutorEnv::builder().write_slice(input).build()?;
    let session = default_executor().execute(env, LEDGER_VM_GUEST_ELF)?;
    Ok(session.journal.bytes)
}

/// The Stellar guest's image ID, in hex.
pub fn stellar_image_id() -> String {
    hex::encode(Digest::from(STELLAR_GUEST_ID).as_bytes())
}

/// Runs the Stellar guest on `input`. Returns its journal, and how many cycles the
/// checks took. No proof is made.
pub fn check_ledgers(input: &[u8]) -> Result<(Journal, u64)> {
    let (journal, cycles) = run(STELLAR_GUEST_ELF, input)?;
    let journal = Journal::decode(&journal)
        .map_err(|error| anyhow!("the guest's journal is not one: {error:?}"))?;
    Ok((journal, cycles))
}

/// The price guest's image ID, in hex.
pub fn price_image_id() -> String {
    hex::encode(Digest::from(PRICE_GUEST_ID).as_bytes())
}

/// Runs the price guest on `input`. Returns its journal, and how many cycles that took.
/// No proof is made.
pub fn check_prices(input: &[u8]) -> Result<(PriceJournal, u64)> {
    let (journal, cycles) = run(PRICE_GUEST_ELF, input)?;
    let journal = PriceJournal::decode(&journal)
        .map_err(|error| anyhow!("the guest's journal is not one: {error:?}"))?;
    Ok((journal, cycles))
}

/// Executes a guest, and counts the cycles of its own work: without what RISC Zero adds
/// for moving memory and for filling up the last piece.
fn run(guest: &[u8], input: &[u8]) -> Result<(Vec<u8>, u64)> {
    let env = ExecutorEnv::builder().write_slice(input).build()?;
    let session = default_executor().execute(env, guest)?;
    let cycles = session.cycles();
    Ok((session.journal.bytes, cycles))
}

/// Makes a real Groth16 proof of the tiny guest running on `payload`, and checks it.
pub fn prove(payload: &[u8]) -> Result<Artifact> {
    let length = u32::try_from(payload.len()).context("the payload is too long")?;
    let input = [&length.to_be_bytes(), payload].concat();
    let stark = prove_stark(Guest::Echo, &input, SEGMENT_LIMIT_PO2)?;
    wrap(Guest::Echo, &stark)
}
