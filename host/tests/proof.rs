//! Checks the committed Milestone 2 proof against the guest built on this machine.

use ledger_vm_core::ECHO_DOMAIN;
use ledger_vm_host::{execute, image_id};
use methods::LEDGER_VM_GUEST_ELF;
use proof_artifact::Artifact;
use sha2::{Digest, Sha256};

const PAYLOAD: &[u8] = include_bytes!("../../proofs/milestone-2/payload.txt");

fn proof() -> Artifact {
    let file = include_str!("../../proofs/milestone-2/proof.json");
    serde_json::from_str(file).unwrap()
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// The canonical input holding the payload.
fn input() -> Vec<u8> {
    let mut bytes = (PAYLOAD.len() as u32).to_be_bytes().to_vec();
    bytes.extend_from_slice(PAYLOAD);
    bytes
}

#[test]
fn is_a_valid_proof_of_the_guest_built_here() {
    let guest = hex::decode(image_id()).unwrap().try_into().unwrap();
    assert_eq!(proof().verify(guest), Ok(()));
    assert_eq!(proof().guest_build_hash, sha256(LEDGER_VM_GUEST_ELF));
}

#[test]
fn published_the_tagged_digest_of_the_payload() {
    let expected = sha256(&[ECHO_DOMAIN, PAYLOAD].concat());
    assert_eq!(proof().journal, expected);
    assert_eq!(proof().input_manifest_hash, sha256(&input()));
    assert_eq!(execute(&input()).unwrap(), expected);
}
