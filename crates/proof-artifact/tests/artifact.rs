//! Runs the checks on a real proof: the one experiments/groth16-check made on
//! 27 December 2026.

use proof_artifact::{Artifact, ProvingMetadata, Rejection, SELECTOR};
use risc0_zkvm::{
    sha::{Digestible, Impl, Sha256},
    FakeReceipt, Groth16ReceiptVerifierParameters, InnerReceipt, Receipt, ReceiptClaim,
};

const INPUT: &[u8] = b"LedgerVM proof check";
const GUEST_BINARY: &[u8] = b"stands in for the guest binary";

fn image_id() -> [u8; 32] {
    hex::decode("6c9f5dfec71893e53876a1b723561da2d65cbd716e086e3d451de3ec182f0cbf")
        .unwrap()
        .try_into()
        .unwrap()
}

fn metadata() -> ProvingMetadata {
    ProvingMetadata {
        finished_at: 1_798_329_600,
        seconds: 237,
        segments: 1,
        total_cycles: 32_768,
        user_cycles: 7_245,
        segment_limit_po2: 20,
        gpus: vec![],
        peak_gpu_memory_mib: None,
        cpu: "a test".into(),
        cpu_threads: 16,
        memory_mib: 7_642,
        peak_memory_mib: 7_630,
        wrap_seconds: None,
    }
}

fn receipt() -> Receipt {
    let file = include_str!("../../../experiments/groth16-check/artifacts/receipt.json");
    serde_json::from_str(file).unwrap()
}

fn proof() -> Artifact {
    Artifact::from_receipt(&receipt(), image_id(), INPUT, GUEST_BINARY, metadata()).unwrap()
}

/// What `change` turns the real proof into, checked against the right image ID.
fn after(change: impl FnOnce(&mut Artifact)) -> Result<(), Rejection> {
    let mut proof = proof();
    change(&mut proof);
    proof.verify(image_id())
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    (*Impl::hash_bytes(bytes)).into()
}

#[test]
fn accepts_a_real_proof() {
    assert_eq!(proof().verify(image_id()), Ok(()));
}

#[test]
fn records_what_the_receipt_and_the_prover_held() {
    let proof = proof();
    assert_eq!(proof.seal.len(), 260);
    assert_eq!(proof.seal[..4], SELECTOR);
    assert_eq!(proof.journal, sha256(INPUT));
    assert_eq!(proof.journal_digest, sha256(&proof.journal));
    assert_eq!(proof.input_manifest_hash, sha256(INPUT));
    assert_eq!(proof.guest_build_hash, sha256(GUEST_BINARY));
    assert_eq!(proof.network_id, None);
}

#[test]
fn has_the_selector_of_the_pinned_release() {
    let parameters = Groth16ReceiptVerifierParameters::default().digest();
    assert_eq!(parameters.as_bytes()[..4], SELECTOR);
}

#[test]
fn refuses_to_make_a_proof_file_from_a_dev_mode_receipt() {
    let claim = ReceiptClaim::ok(image_id(), INPUT.to_vec());
    let fake = Receipt::new(InnerReceipt::Fake(FakeReceipt::new(claim)), INPUT.to_vec());
    let refused = Artifact::from_receipt(&fake, image_id(), INPUT, GUEST_BINARY, metadata());
    assert_eq!(refused.unwrap_err(), Rejection::NotGroth16);
}

#[test]
fn refuses_a_proof_of_another_guest() {
    let mut other = image_id();
    other[0] ^= 1;
    assert_eq!(proof().verify(other), Err(Rejection::ImageId));
    // Writing the expected ID into the file does not help: the proof is still of the old one.
    let mut relabelled = proof();
    relabelled.image_id = other;
    assert_eq!(relabelled.verify(other), Err(Rejection::Proof));
}

#[test]
fn refuses_a_changed_journal() {
    let digest_left_alone = after(|p| p.journal[0] ^= 1);
    assert_eq!(digest_left_alone, Err(Rejection::JournalDigest));

    let digest_updated = after(|p| {
        p.journal[0] ^= 1;
        p.journal_digest = sha256(&p.journal);
    });
    assert_eq!(digest_updated, Err(Rejection::Proof));

    let longer = after(|p| {
        p.journal.push(0);
        p.journal_digest = sha256(&p.journal);
    });
    assert_eq!(longer, Err(Rejection::Proof));
}

#[test]
fn refuses_a_changed_seal() {
    // One byte in each of the eight numbers the proof is made of.
    for number in 0..8 {
        let changed = after(|p| p.seal[4 + number * 32 + 31] ^= 1);
        assert_eq!(changed, Err(Rejection::Proof), "number {number}");
    }
}

/// RISC Zero's own check ignores the highest bits of some of these numbers. It would take
/// other spellings of the same proof, which a contract may refuse.
#[test]
fn refuses_another_spelling_of_the_same_proof() {
    for number in 0..8 {
        for bit in [0x80, 0x40] {
            let changed = after(|p| p.seal[4 + number * 32] ^= bit);
            assert_eq!(changed, Err(Rejection::Proof), "number {number}, {bit:#x}");
        }
    }
}

#[test]
fn refuses_a_seal_of_another_length() {
    assert_eq!(after(|p| p.seal.push(0)), Err(Rejection::SealLength));
    assert_eq!(after(|p| p.seal.truncate(259)), Err(Rejection::SealLength));
    assert_eq!(after(|p| p.seal.clear()), Err(Rejection::SealLength));
}

#[test]
fn refuses_every_other_selector() {
    // The 3.1.0 verifier's, which accepts forged proofs, and the dev-mode one.
    for selector in [[0xe7, 0x1e, 0x66, 0x20], [0xff; 4]] {
        let in_both = after(|p| {
            p.selector = selector;
            p.seal[..4].copy_from_slice(&selector);
        });
        assert_eq!(in_both, Err(Rejection::Selector));
        let in_the_seal = after(|p| p.seal[..4].copy_from_slice(&selector));
        assert_eq!(in_the_seal, Err(Rejection::Selector));
        let in_the_field = after(|p| p.selector = selector);
        assert_eq!(in_the_field, Err(Rejection::Selector));
    }
}

#[test]
fn refuses_another_format_release_or_setup() {
    let format = after(|p| p.schema_version = 2);
    assert_eq!(format, Err(Rejection::SchemaVersion));
    let release = after(|p| p.risc0_version = "3.1.0".into());
    assert_eq!(release, Err(Rejection::Risc0Version));
    let setup = after(|p| p.trusted_setup_id[0] ^= 1);
    assert_eq!(setup, Err(Rejection::TrustedSetup));
}

/// This guest's journal names no network, so its file must not either.
#[test]
fn refuses_a_file_that_names_a_network_its_journal_does_not() {
    let claimed = after(|p| p.network_id = Some("testnet".into()));
    assert_eq!(claimed, Err(Rejection::NetworkClaim));
}

#[test]
fn survives_being_written_and_read_back() {
    let file = serde_json::to_string(&proof()).unwrap();
    let read: Artifact = serde_json::from_str(&file).unwrap();
    assert_eq!(read, proof());
    assert_eq!(read.verify(image_id()), Ok(()));
}

#[test]
fn refuses_a_file_with_unknown_or_missing_fields() {
    let mut file = serde_json::to_value(proof()).unwrap();
    file["verified"] = true.into();
    assert!(serde_json::from_value::<Artifact>(file).is_err());

    let mut file = serde_json::to_value(proof()).unwrap();
    file.as_object_mut().unwrap().remove("journal_digest");
    assert!(serde_json::from_value::<Artifact>(file).is_err());
}
