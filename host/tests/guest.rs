//! Runs the real guest in the RISC Zero executor.

use ledger_vm_core::ECHO_DOMAIN;
use ledger_vm_host::{execute, image_id};
use sha2::{Digest, Sha256};

/// The canonical input holding `payload`.
fn input(payload: &[u8]) -> Vec<u8> {
    let mut bytes = (payload.len() as u32).to_be_bytes().to_vec();
    bytes.extend_from_slice(payload);
    bytes
}

/// What the guest must answer, computed here with a different SHA-256.
fn tagged_digest(payload: &[u8]) -> Vec<u8> {
    let digest = Sha256::new()
        .chain_update(ECHO_DOMAIN)
        .chain_update(payload)
        .finalize();
    digest.to_vec()
}

#[test]
fn journals_the_tagged_digest_of_the_payload() {
    assert_eq!(execute(&input(b"hello")).unwrap(), tagged_digest(b"hello"));
    assert_eq!(execute(&input(b"")).unwrap(), tagged_digest(b""));
}

#[test]
fn refuses_trailing_bytes() {
    let mut bytes = input(b"hello");
    bytes.push(0);
    let error = execute(&bytes).unwrap_err();
    assert!(format!("{error:#}").contains("LengthMismatch"), "{error:#}");
}

#[test]
fn refuses_an_input_without_a_length() {
    let error = execute(&[0, 0]).unwrap_err();
    assert!(format!("{error:#}").contains("MissingLength"), "{error:#}");
}

#[test]
fn has_the_documented_image_id() {
    assert_eq!(image_id(), include_str!("../../methods/IMAGE_ID").trim());
}
