//! Makes real proofs, in two steps. Works only on x86_64 Linux.
//!
//! The first step proves the run, piece by piece, and joins the pieces into one STARK proof.
//! It takes nearly all of the time. The second turns that into a Groth16 proof, which is small
//! enough for a contract. Without the `cuda` feature it needs Docker.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use methods::{LEDGER_VM_GUEST_ELF, LEDGER_VM_GUEST_ID, PRICE_GUEST_ELF, PRICE_GUEST_ID};
use proof_artifact::{Artifact, ProvingMetadata, Stark};
use risc0_zkvm::{default_prover, sha::Digest, ExecutorEnv, ProverOpts};

use crate::machine;

/// RISC Zero's default size limit for the pieces a run is proved in, fixed here because it
/// decides how much memory proving takes. Each step down halves that, and doubles the pieces.
pub const SEGMENT_LIMIT_PO2: u32 = 20;

/// The guests that can be proved.
#[derive(Clone, Copy, Debug)]
pub enum Guest {
    /// The tiny one of Milestone 1.
    Echo,
    /// The one that works out prices.
    Prices,
}

impl Guest {
    fn binary(self) -> &'static [u8] {
        match self {
            Self::Echo => LEDGER_VM_GUEST_ELF,
            Self::Prices => PRICE_GUEST_ELF,
        }
    }

    pub fn image_id(self) -> [u8; 32] {
        Digest::from(match self {
            Self::Echo => LEDGER_VM_GUEST_ID,
            Self::Prices => PRICE_GUEST_ID,
        })
        .into()
    }
}

/// Proves that `guest` ran on `input`, and checks that proof.
pub fn prove_stark(guest: Guest, input: &[u8], segment_limit_po2: u32) -> Result<Stark> {
    let env = ExecutorEnv::builder()
        .segment_limit_po2(segment_limit_po2)
        .write_slice(input)
        .build()?;

    let memory = machine::MemoryWatch::start();
    let started = Instant::now();
    let proved = default_prover().prove_with_opts(env, guest.binary(), &ProverOpts::succinct())?;
    let seconds = started.elapsed().as_secs();
    let peak = memory.stop();

    let on_gpu = cfg!(feature = "cuda");
    let notes = ProvingMetadata {
        finished_at: now()?,
        seconds,
        segments: proved.stats.segments as u64,
        total_cycles: proved.stats.total_cycles,
        user_cycles: proved.stats.user_cycles,
        segment_limit_po2,
        gpus: if on_gpu { machine::gpus() } else { vec![] },
        peak_gpu_memory_mib: peak.gpu_mib.filter(|_| on_gpu),
        cpu: machine::cpu(),
        cpu_threads: std::thread::available_parallelism()?.get() as u64,
        memory_mib: machine::memory_mib(),
        peak_memory_mib: peak.memory_mib,
        wrap_seconds: None,
    };
    let image_id = guest.image_id();
    let stark = Stark::from_receipt(&proved.receipt, image_id, input, guest.binary(), notes)?;
    stark.verify(image_id)?;
    Ok(stark)
}

/// Turns a STARK proof into a Groth16 proof of the same run, and checks that one too.
pub fn wrap(guest: Guest, stark: &Stark) -> Result<Artifact> {
    let image_id = guest.image_id();
    let receipt = stark.verify(image_id).context("the STARK proof")?;

    let memory = machine::MemoryWatch::start();
    let started = Instant::now();
    let wrapped = default_prover().compress(&ProverOpts::groth16(), &receipt)?;
    let seconds = started.elapsed().as_secs();
    let peak = memory.stop();

    let before = &stark.proving_metadata;
    let notes = ProvingMetadata {
        finished_at: now()?,
        seconds: before.seconds + seconds,
        peak_gpu_memory_mib: before
            .peak_gpu_memory_mib
            .max(peak.gpu_mib.filter(|_| cfg!(feature = "cuda"))),
        peak_memory_mib: before.peak_memory_mib.max(peak.memory_mib),
        wrap_seconds: Some(seconds),
        ..before.clone()
    };
    let artifact = Artifact {
        // The input itself is not needed for this step, so only its hash is at hand.
        input_manifest_hash: stark.input_manifest_hash,
        ..Artifact::from_receipt(&wrapped, image_id, &[], guest.binary(), notes)?
    };
    artifact.verify(image_id)?;
    Ok(artifact)
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
