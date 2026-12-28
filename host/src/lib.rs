//! Runs the guests, and proves one of them.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Context, Result};
use ledger_vm_core::Journal;
use methods::{
    LEDGER_VM_GUEST_ELF, LEDGER_VM_GUEST_ID, PRICE_GUEST_ELF, PRICE_GUEST_ID, STELLAR_GUEST_ELF,
    STELLAR_GUEST_ID,
};
use price_journal::PriceJournal;
use proof_artifact::{Artifact, ProvingMetadata};
use risc0_zkvm::{default_executor, default_prover, sha::Digest, ExecutorEnv, ProverOpts};

mod machine;

/// RISC Zero's default size limit for the pieces a run is proved in, fixed here
/// because it decides how much memory proving takes.
const SEGMENT_LIMIT_PO2: u32 = 20;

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

/// Makes a real Groth16 proof of the guest running on `payload`, and checks it.
/// Works only on x86_64 Linux. Without the `cuda` feature the last step needs Docker.
pub fn prove(payload: &[u8]) -> Result<Artifact> {
    let length = u32::try_from(payload.len()).context("the payload is too long")?;
    let input = [&length.to_be_bytes(), payload].concat();
    let env = ExecutorEnv::builder()
        .segment_limit_po2(SEGMENT_LIMIT_PO2)
        .write_slice(&input)
        .build()?;

    let memory = machine::MemoryWatch::start();
    let started = Instant::now();
    let proved =
        default_prover().prove_with_opts(env, LEDGER_VM_GUEST_ELF, &ProverOpts::groth16())?;
    let seconds = started.elapsed().as_secs();
    let peak = memory.stop();

    let on_gpu = cfg!(feature = "cuda");
    let notes = ProvingMetadata {
        finished_at: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        seconds,
        segments: proved.stats.segments as u64,
        total_cycles: proved.stats.total_cycles,
        user_cycles: proved.stats.user_cycles,
        segment_limit_po2: SEGMENT_LIMIT_PO2,
        gpus: if on_gpu { machine::gpus() } else { vec![] },
        peak_gpu_memory_mib: peak.gpu_mib.filter(|_| on_gpu),
        cpu: machine::cpu(),
        cpu_threads: std::thread::available_parallelism()?.get() as u64,
        memory_mib: machine::memory_mib(),
        peak_memory_mib: peak.memory_mib,
    };

    let image_id = Digest::from(LEDGER_VM_GUEST_ID).into();
    let artifact = Artifact::from_receipt(
        &proved.receipt,
        image_id,
        &input,
        LEDGER_VM_GUEST_ELF,
        notes,
    )?;
    artifact.verify(image_id)?;
    Ok(artifact)
}
