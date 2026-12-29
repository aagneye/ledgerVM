//! Runs the program on committed proofs, and on changed copies.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::Value;

const PROOF: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../proofs/milestone-2/proof.json"
);

/// The same price of twelve testnet ledgers, proved in the two ways.
const PRICE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../proofs/milestone-8/testnet-6497651-6497662/proof.json"
);
const PRICE_STARK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../proofs/milestone-8/testnet-6497651-6497662/stark.json"
);

/// Whether the program succeeded, and everything it printed.
fn run(args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ledgervm"))
        .args(args)
        .output()
        .unwrap();
    let printed = [output.stdout, output.stderr].concat();
    (output.status.success(), String::from_utf8(printed).unwrap())
}

fn verify(path: &str) -> (bool, String) {
    run(&["verify", path])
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

/// The files in this folder and below it.
fn files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .flat_map(|path| match path.is_dir() {
            true => files(&path),
            false => vec![path],
        })
        .collect()
}

#[test]
fn accepts_every_proof_in_this_repository() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../proofs");
    let mut proofs = files(&folder);
    proofs.retain(|file| file.extension().is_some_and(|name| name == "json"));
    assert!(proofs.len() >= 8, "{proofs:?}");
    for proof in proofs {
        let (accepted, printed) = verify(proof.to_str().unwrap());
        assert!(accepted, "{}: {printed}", proof.display());
    }
}

#[test]
fn shows_the_price_that_a_proof_is_about() {
    for (path, kind) in [
        (PRICE, "a real Groth16 proof"),
        (
            PRICE_STARK,
            "a real STARK proof, which no contract can check",
        ),
    ] {
        let (accepted, printed) = verify(path);
        assert!(accepted, "{printed}");
        for line in [
            "VALID",
            kind,
            "(methods/price-guest/IMAGE_ID)",
            "Stellar testnet",
            "6497651 to 6497662",
            "price of      XLM",
            "USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5",
            "TWAP          1.56592268940953",
            "VWAP          1.56583414597681",
            "10: 7646.1770071 for 11972.6450439",
        ] {
            assert!(printed.contains(line), "{line}: {printed}");
        }
    }
}

/// A contract created with the image ID of another guest could never take a price.
#[test]
fn settings_name_the_price_guest() {
    let (succeeded, printed) = run(&["settings", "pubnet", "native", "native"]);
    assert!(succeeded, "{printed}");
    let settings: Value = serde_json::from_str(&printed).unwrap();
    let price_guest = include_str!("../../methods/price-guest/IMAGE_ID").trim();
    assert_eq!(settings["image_id"], price_guest);
}

#[test]
fn says_which_line_of_a_file_is_damaged() {
    for (path, field) in [(PRICE, "journal"), (PRICE_STARK, "receipt")] {
        let file = fs::read_to_string(path).unwrap();
        let start = format!("\"{field}\": \"0");
        // A letter that no hex number has.
        let damaged = file.replacen(&start, &format!("\"{field}\": \"g"), 1);
        assert_ne!(damaged, file);
        let line = 1 + file.lines().position(|line| line.contains(&start)).unwrap();
        let copy = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("damaged-{field}.json"));
        fs::write(&copy, damaged).unwrap();
        let (accepted, printed) = verify(copy.to_str().unwrap());
        assert!(!accepted);
        let expected = format!("not a LedgerVM proof file (line {line}, ");
        assert!(printed.contains(&expected), "{expected}: {printed}");
    }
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
