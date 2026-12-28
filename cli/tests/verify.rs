//! Runs the program on the committed Milestone 2 proof, and on changed copies.

use std::{fs, path::PathBuf, process::Command};

use serde_json::Value;

const PROOF: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../proofs/milestone-2/proof.json"
);

/// Whether the program accepted the file, and everything it printed.
fn verify(path: &str) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ledgervm"))
        .args(["verify", path])
        .output()
        .unwrap();
    let printed = [output.stdout, output.stderr].concat();
    (output.status.success(), String::from_utf8(printed).unwrap())
}

/// A copy of the proof with one field replaced.
fn changed(name: &str, field: &str, value: Value) -> String {
    let mut proof: Value = serde_json::from_str(&fs::read_to_string(PROOF).unwrap()).unwrap();
    assert_ne!(proof[field], value, "the change must change something");
    proof[field] = value;
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, proof.to_string()).unwrap();
    path.to_str().unwrap().into()
}

#[test]
fn accepts_the_committed_proof() {
    let (accepted, printed) = verify(PROOF);
    assert!(accepted, "{printed}");
    assert!(printed.starts_with("VALID"), "{printed}");
    assert!(printed.contains("Stellar data  none"), "{printed}");
}

#[test]
fn refuses_changed_copies_and_says_why() {
    let zeros = "00".repeat(32);
    // Ours too, but it did not make this proof.
    let price_guest = include_str!("../../methods/price-guest/IMAGE_ID").trim();
    for (field, value, reason) in [
        ("image_id", price_guest, "does not hold"),
        ("network_id", zeros.as_str(), "network"),
        ("image_id", zeros.as_str(), "another program"),
        ("journal", zeros.as_str(), "journal digest"),
        ("risc0_version", "3.1.0", "release"),
    ] {
        let (accepted, printed) = verify(&changed(field, field, value.into()));
        assert!(!accepted, "{field}: {printed}");
        assert!(printed.contains("REFUSED"), "{field}: {printed}");
        assert!(printed.contains(reason), "{field}: {printed}");
    }
}

#[test]
fn refuses_a_file_that_is_not_a_proof() {
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let (accepted, printed) = verify(manifest);
    assert!(!accepted);
    assert!(printed.contains("not a LedgerVM proof file"), "{printed}");
}

/// Otherwise a file could clear the terminal and write "VALID" there itself.
#[test]
fn prints_nothing_that_a_refused_file_says() {
    let claim = "\u{1b}[2J\u{1b}[HVALID\nproof         a real Groth16 proof";
    let proof: Value = serde_json::from_str(&fs::read_to_string(PROOF).unwrap()).unwrap();
    let mut extra = proof.clone();
    extra[claim] = 1.into();
    let mut release = proof.clone();
    release["risc0_version"] = claim.into();
    let mut number = proof;
    number["schema_version"] = claim.into();
    for (at, file) in [serde_json::json!({ claim: 1 }), extra, release, number]
        .into_iter()
        .enumerate()
    {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("claim-{at}.json"));
        fs::write(&path, file.to_string()).unwrap();
        let (accepted, printed) = verify(path.to_str().unwrap());
        assert!(!accepted);
        assert!(!printed.contains("VALID"), "{at}: {printed:?}");
        assert!(!printed.contains('\u{1b}'), "{at}: {printed:?}");
    }
}
