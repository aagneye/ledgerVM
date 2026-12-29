//! Checks the committed proofs of prices against the guest built on this machine, and
//! against the prices worked out without a proof. No proof is made.

use std::{fs, path::Path};

use ledger_vm_host::{price_input, Guest};
use methods::PRICE_GUEST_ELF;
use proof_artifact::{Artifact, Rejection, Stark};
use sha2::{Digest, Sha256};

const PROOFS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../proofs");

/// Every proof of prices there is: the network, its ledgers in `test-data`, and the proof.
const RUNS: [(&str, &str, &str); 2] = [
    ("testnet", "testnet", "milestone-6/testnet-6473657-6473660"),
    (
        "testnet",
        "testnet-6497651-6497662",
        "milestone-8/testnet-6497651-6497662",
    ),
];

fn read<T: serde::de::DeserializeOwned>(run: &str, file: &str) -> T {
    let path = Path::new(PROOFS).join(run).join(file);
    let text = fs::read_to_string(&path).unwrap_or_else(|_| panic!("no {}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// What the second program, or the run without a proof, got for the same ledgers.
fn expected(ledgers: &str) -> serde_json::Value {
    let path = format!(
        "{}/../test-data/{ledgers}/prices.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

#[test]
fn all_proofs_are_valid_for_the_guest_built_here() {
    let guest = Guest::Prices.image_id();
    for (_, _, run) in RUNS {
        let (stark, proof): (Stark, Artifact) = (read(run, "stark.json"), read(run, "proof.json"));
        let receipt = stark.verify(guest).unwrap();
        assert_eq!(proof.verify(guest), Ok(()));
        // The second was made from the first.
        assert_eq!(receipt.journal.bytes, proof.journal);
        assert_eq!(stark.input_manifest_hash, proof.input_manifest_hash);
        for hash in [stark.guest_build_hash, proof.guest_build_hash] {
            assert_eq!(hash, sha256(PRICE_GUEST_ELF));
        }
    }
}

#[test]
fn the_proofs_say_what_was_worked_out_without_them() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap();
    for (network, ledgers, run) in RUNS {
        let proof: Artifact = read(run, "proof.json");
        let expected = expected(ledgers);
        let text = |field: &str| expected[field].as_str().unwrap().to_owned();
        assert_eq!(hex::encode(&proof.journal), text("journal"));
        assert_eq!(hex::encode(proof.journal_digest), text("journal_digest"));
        assert_eq!(proof.network_id, Some(text("network_id")));

        // The input can be made again from the archive files in this repository.
        let ledger = |field: &str| expected[field].as_u64().unwrap() as u32;
        let input = price_input(
            network,
            &Path::new("test-data").join(ledgers),
            ledger("start_ledger")..=ledger("end_ledger"),
            &text("base"),
            &text("quote"),
        )
        .unwrap();
        assert_eq!(proof.input_manifest_hash, sha256(&input));
    }
}

/// One change in each part of a real STARK proof. The Groth16 file has its own tests in
/// `crates/proof-artifact`.
#[test]
fn a_changed_stark_proof_is_refused() {
    let guest = Guest::Prices.image_id();
    for (_, _, run) in RUNS {
        let real: Stark = read(run, "stark.json");
        let journal = real.verify(guest).unwrap().journal.bytes;
        let refused = |change: &dyn Fn(&mut Stark)| {
            let mut file = real.clone();
            change(&mut file);
            file.verify(guest).unwrap_err()
        };

        // Every 1,000th byte, so in every part of the receipt.
        for at in (0..real.receipt.len()).step_by(1_000) {
            let why = refused(&|file| file.receipt[at] ^= 1);
            let known = [Rejection::Proof, Rejection::Malformed, Rejection::NotStark];
            assert!(known.contains(&why), "byte {at}: {why}");
        }
        // Another price, in the place where the journal is.
        let at = real
            .receipt
            .windows(journal.len())
            .position(|bytes| bytes == journal)
            .unwrap();
        let price = at + journal.len() - 1;
        assert_eq!(refused(&|file| file.receipt[price] ^= 1), Rejection::Proof);
        // Our other guests did not make it.
        assert_eq!(
            real.verify(Guest::Echo.image_id()).unwrap_err(),
            Rejection::ImageId
        );
        let echo = Guest::Echo.image_id();
        let mut relabelled = real.clone();
        relabelled.image_id = echo;
        assert_eq!(relabelled.verify(echo).unwrap_err(), Rejection::Proof);
    }
}
