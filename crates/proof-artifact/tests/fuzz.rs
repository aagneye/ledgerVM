//! Gives the proof file readers changed real files, random bytes and hand-made receipts. The
//! properties:
//!
//! 1. **Nothing false is VALID.** A changed `proof.json` does not parse, is refused, or still
//!    says the same about everything the proof covers: the guest, the journal, the seal and the
//!    network. Only the prover's own notes, which nothing proves, may differ.
//! 2. **No bytes pass as a STARK proof** unless they are a real one, and none were made here.
//! 3. **Never a panic.** Both readers promise a `Rejection`, and parsing promises an error.
//!
//! `LEDGERVM_FUZZ_ROUNDS` sets how long it runs, and `LEDGERVM_FUZZ_SEED` where it starts. A
//! failure names its seed and round.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::OnceLock;

use proof_artifact::{Artifact, ProvingMetadata, Rejection, Stark};
use risc0_zkvm::Receipt;

#[path = "../../price-journal/tests/random/mod.rs"]
mod random;
use random::{rounds, Random};

/// A Groth16 check takes some milliseconds, more without optimization.
const ROUNDS: u64 = 2_000;

const FILE: &str = include_str!("../../../proofs/milestone-2/proof.json");

/// Property 3.
fn never_panics<T>(what: &str, run: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| panic!("a panic: {what}"))
}

/// The real file, and the guest it is about. Checked once, because a check is slow.
fn real() -> (Artifact, [u8; 32]) {
    static REAL: OnceLock<Artifact> = OnceLock::new();
    let file = REAL.get_or_init(|| {
        let file: Artifact = serde_json::from_str(FILE).unwrap();
        assert_eq!(file.verify(file.image_id), Ok(()));
        file
    });
    (file.clone(), file.image_id)
}

/// Everything in the file that the proof covers, or that is checked against it.
fn covered(file: &Artifact) -> impl PartialEq + std::fmt::Debug {
    let Artifact {
        schema_version,
        image_id,
        seal,
        selector,
        journal,
        journal_digest,
        // The proof does not cover these three.
        guest_build_hash: _,
        input_manifest_hash: _,
        proving_metadata: _,
        risc0_version,
        trusted_setup_id,
        network_id,
    } = file.clone();
    let ids = (schema_version, image_id, selector, trusted_setup_id);
    (
        ids,
        seal,
        journal,
        journal_digest,
        risc0_version,
        network_id,
    )
}

/// Property 1.
fn refused_or_same(text: &[u8], what: &str) {
    let (real, image_id) = real();
    never_panics(what, || {
        let Ok(file) = serde_json::from_slice::<Artifact>(text) else {
            return;
        };
        if file.verify(image_id).is_ok() {
            assert_eq!(covered(&file), covered(&real), "wrongly valid: {what}");
        }
    });
}

#[test]
fn changed_text_is_never_wrongly_valid() {
    let mut random = Random::from_env();
    for round in 0..rounds(ROUNDS) {
        let what = format!("seed {}, round {round}", random.0);
        let mut text = FILE.as_bytes().to_vec();
        for _ in 0..=random.below(3) {
            if text.is_empty() {
                break;
            }
            let at = random.below(text.len());
            let some = 1 + random.below(40.min(text.len() - at));
            match random.below(6) {
                0 => text[at] = random.next() as u8,
                // Stays hex, so it gets past the parser.
                1 | 2 => text[at] = b"0123456789abcdefABCDEF\",:{}[]-.e"[random.below(32)],
                3 => drop(text.drain(at..at + some)),
                4 => {
                    let copy = text[at..at + some].to_vec();
                    let to = random.below(text.len());
                    text.splice(to..to, copy);
                }
                _ => text.truncate(at + 1),
            }
        }
        refused_or_same(&text, &what);
    }
}

#[test]
fn changed_fields_are_never_wrongly_valid() {
    let mut random = Random::from_env();
    for round in 0..rounds(ROUNDS) {
        let what = format!("seed {}, round {round}", random.0);
        let (mut file, _) = real();
        let number = random.next();
        let bit = 1 << random.below(8);
        match random.below(12) {
            0 => file.schema_version = number as u32,
            1 => file.image_id[random.below(32)] ^= bit,
            2 | 3 => {
                let at = random.below(file.seal.len());
                file.seal[at] ^= bit;
            }
            4 => file.seal.truncate(random.below(260)),
            5 => file.seal.extend([number as u8; 32]),
            6 => file.selector[random.below(4)] ^= bit,
            7 => {
                let at = random.below(file.journal.len());
                file.journal[at] ^= bit;
            }
            8 => {
                // With a digest that fits it.
                file.journal.push(number as u8);
                let digest =
                    <risc0_zkvm::sha::Impl as risc0_zkvm::sha::Sha256>::hash_bytes(&file.journal);
                file.journal_digest = (*digest).into();
            }
            9 => file.journal_digest[random.below(32)] ^= bit,
            10 => file.trusted_setup_id[random.below(32)] ^= bit,
            _ => file.network_id = Some(hex::encode(number.to_be_bytes())),
        }
        refused_or_same(&serde_json::to_vec(&file).unwrap(), &what);
    }
}

// --- The STARK file ---

fn notes() -> ProvingMetadata {
    real().0.proving_metadata
}

/// A file as somebody could write it by hand, around any bytes.
fn stark(receipt: Vec<u8>) -> Stark {
    Stark {
        schema_version: 1,
        image_id: [7; 32],
        receipt,
        guest_build_hash: [0; 32],
        risc0_version: "3.2.0".into(),
        input_manifest_hash: [0; 32],
        proving_metadata: notes(),
    }
}

/// Property 2.
fn refused(receipt: Vec<u8>, what: &str) -> Rejection {
    let file = stark(receipt);
    let result = never_panics(what, || file.verify([7; 32]).map(drop));
    result.expect_err(what)
}

#[test]
fn random_bytes_are_no_stark_proof() {
    let mut random = Random::from_env();
    for round in 0..rounds(ROUNDS) * 10 {
        let what = format!("seed {}, round {round}", random.0);
        // The kind of receipt comes first, and small numbers make lengths that fit.
        let mut bytes = vec![random.below(5) as u8];
        for _ in 0..random.below(200) {
            let number = match random.below(4) {
                0 => random.next() as u32,
                _ => random.below(4) as u32,
            };
            bytes.extend(number.to_le_bytes());
        }
        refused(bytes, &what);
    }
}

#[test]
fn a_changed_receipt_of_another_kind_is_no_stark_proof() {
    let file = include_str!("../../../experiments/groth16-check/artifacts/receipt.json");
    let receipt: Receipt = serde_json::from_str(file).unwrap();
    let real = borsh::to_vec(&receipt).unwrap();
    let mut random = Random::from_env();
    for round in 0..rounds(ROUNDS) * 10 {
        let what = format!("seed {}, round {round}", random.0);
        let mut bytes = real.clone();
        // Often turns it into another kind.
        bytes[0] = random.below(5) as u8;
        for _ in 0..random.below(4) {
            let at = random.below(bytes.len());
            match random.below(3) {
                0 => bytes[at] ^= 1 << random.below(8),
                1 => bytes.truncate(at + 1),
                _ => bytes.insert(at, random.next() as u8),
            }
        }
        refused(bytes, &what);
    }
}
