//! What must not pass as a STARK proof. Real ones are in `proofs/`, and `prices.rs` checks them.

use proof_artifact::{ProvingMetadata, Rejection, Stark};
use risc0_zkvm::{FakeReceipt, InnerReceipt, Receipt, ReceiptClaim};

const IMAGE_ID: [u8; 32] = [7; 32];

fn notes() -> ProvingMetadata {
    let file = include_str!("../../../proofs/milestone-2/proof.json");
    let file: serde_json::Value = serde_json::from_str(file).unwrap();
    serde_json::from_value(file["proving_metadata"].clone()).unwrap()
}

/// The Groth16 receipt of `experiments/groth16-check`: a valid proof, of the other kind.
fn groth16() -> Receipt {
    let file = include_str!("../../../experiments/groth16-check/artifacts/receipt.json");
    serde_json::from_str(file).unwrap()
}

/// A file as somebody could write it by hand, around any receipt.
fn file_with(receipt: Vec<u8>) -> Stark {
    Stark {
        schema_version: 1,
        image_id: IMAGE_ID,
        receipt,
        guest_build_hash: [0; 32],
        risc0_version: "3.2.0".into(),
        input_manifest_hash: [0; 32],
        proving_metadata: notes(),
    }
}

#[test]
fn is_made_only_from_a_stark_receipt() {
    let claim = ReceiptClaim::ok(IMAGE_ID, vec![1]);
    let fake = Receipt::new(InnerReceipt::Fake(FakeReceipt::new(claim)), vec![1]);
    for receipt in [groth16(), fake] {
        let made = Stark::from_receipt(&receipt, IMAGE_ID, b"input", b"guest", notes());
        assert_eq!(made.unwrap_err(), Rejection::NotStark);
        // Nor does it help to write the file by hand.
        let file = file_with(borsh::to_vec(&receipt).unwrap());
        assert_eq!(file.verify(IMAGE_ID).unwrap_err(), Rejection::NotStark);
    }
}

#[test]
fn refuses_bytes_that_are_no_receipt() {
    let refused = |receipt| file_with(receipt).verify(IMAGE_ID).unwrap_err();
    assert_eq!(refused(vec![]), Rejection::NotStark);
    // 1 is how a succinct receipt begins.
    for rest in [0, 1, 0xff] {
        let receipt = [vec![1], vec![rest; 100]].concat();
        assert_eq!(refused(receipt), Rejection::Malformed);
    }
}

/// A composite receipt can hold composite receipts. RISC Zero reads them without a limit, so a
/// file of 900 kB would end this program without a reason.
#[test]
fn refuses_receipts_inside_receipts_without_reading_them() {
    let nested = [0, 0, 0, 0, 0, 1, 0, 0, 0].repeat(100_000);
    let refused = file_with(nested).verify(IMAGE_ID).unwrap_err();
    assert_eq!(refused, Rejection::NotStark);
}

#[test]
fn refuses_another_format_release_or_guest_before_reading_the_receipt() {
    let refused = |change: fn(&mut Stark)| {
        let mut file = file_with(vec![]);
        change(&mut file);
        file.verify(IMAGE_ID).unwrap_err()
    };
    assert_eq!(refused(|f| f.schema_version = 2), Rejection::SchemaVersion);
    let old = refused(|f| f.risc0_version = "3.1.0".into());
    assert_eq!(old, Rejection::Risc0Version);
    assert_eq!(refused(|f| f.image_id[0] ^= 1), Rejection::ImageId);
}
