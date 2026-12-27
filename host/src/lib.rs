//! Runs the guest without proving it.

use anyhow::Result;
use methods::{LEDGER_VM_GUEST_ELF, LEDGER_VM_GUEST_ID};
use risc0_zkvm::{default_executor, sha::Digest, ExecutorEnv};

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
