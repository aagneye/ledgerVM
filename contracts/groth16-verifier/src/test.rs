// Changed by LedgerVM: the three test values below are from proofs/milestone-2/proof.json,
// because the original ones belong to RISC Zero 3.0.0.

extern crate std;

use soroban_sdk::{Bytes, BytesN, Env};
use std::println;

use crate::{RiscZeroGroth16Verifier, RiscZeroGroth16VerifierClient};

/// Test seal data for benchmarks
const TEST_SEAL: [u8; 260] = [
    47, 52, 183, 98, 45, 68, 168, 205, 219, 92, 107, 158, 19, 214, 157, 110, 254, 238, 189, 53, 46,
    248, 139, 47, 33, 251, 76, 97, 8, 249, 93, 171, 217, 67, 55, 127, 40, 74, 232, 169, 156, 36,
    255, 195, 167, 31, 115, 138, 194, 11, 82, 60, 26, 18, 79, 204, 154, 61, 37, 45, 184, 79, 140,
    86, 132, 98, 224, 243, 21, 184, 110, 244, 69, 68, 245, 134, 61, 82, 96, 78, 40, 252, 239, 110,
    99, 118, 106, 38, 30, 1, 75, 139, 136, 180, 106, 66, 72, 151, 215, 222, 18, 32, 121, 133, 226,
    6, 201, 223, 112, 201, 80, 133, 156, 38, 194, 228, 32, 60, 40, 5, 11, 120, 101, 218, 125, 162,
    163, 24, 215, 253, 113, 122, 14, 100, 72, 209, 36, 203, 239, 251, 254, 255, 20, 176, 18, 151,
    10, 90, 51, 60, 162, 139, 242, 221, 225, 231, 175, 196, 57, 98, 217, 232, 11, 254, 11, 249,
    248, 217, 252, 132, 33, 151, 240, 215, 69, 128, 167, 95, 156, 85, 215, 80, 152, 54, 117, 119,
    37, 253, 159, 246, 234, 54, 45, 83, 34, 72, 22, 61, 10, 131, 254, 59, 115, 179, 28, 237, 166,
    234, 61, 53, 26, 8, 50, 164, 52, 93, 76, 197, 134, 166, 19, 20, 34, 151, 207, 235, 205, 111,
    28, 35, 190, 65, 119, 122, 177, 202, 146, 6, 245, 114, 140, 132, 24, 68, 154, 54, 53, 88, 225,
    219, 185, 165, 64, 221, 36, 118, 113, 233, 128, 12,
];

/// Test image ID (hex decoded)
const TEST_IMAGE_ID: [u8; 32] = [
    0x53, 0x65, 0x9d, 0x21, 0x2f, 0x5a, 0x1d, 0x58, 0x9a, 0x5b, 0xfa, 0x56, 0xb3, 0x1b, 0x95, 0x40,
    0x77, 0x8c, 0x9c, 0xfe, 0x4c, 0xff, 0xcc, 0x43, 0x03, 0xa8, 0x62, 0x49, 0x00, 0x08, 0x27, 0xe0,
];

/// Test journal data
const TEST_JOURNAL: [u8; 32] = [
    0xf5, 0x2c, 0xc8, 0xe6, 0x3c, 0xf3, 0x1d, 0x64, 0x2b, 0x1a, 0xf5, 0x38, 0x32, 0x4c, 0x31, 0x7e,
    0xef, 0xc9, 0x1c, 0xd4, 0x92, 0xc0, 0x62, 0x4c, 0x39, 0x3d, 0xda, 0xe7, 0xcb, 0xc3, 0xcf, 0x56,
];

/// Helper to setup test environment and client
fn setup_test() -> (Env, RiscZeroGroth16VerifierClient<'static>) {
    let env = Env::default();
    let contract_id = env.register(RiscZeroGroth16Verifier, ());
    let client = RiscZeroGroth16VerifierClient::new(&env, &contract_id);
    (env, client)
}

/// Helper to prepare test inputs
fn prepare_inputs(env: &Env) -> (Bytes, BytesN<32>, BytesN<32>) {
    let seal = Bytes::from_slice(env, &TEST_SEAL);
    let image_id = BytesN::from_array(env, &TEST_IMAGE_ID);
    let journal_digest = env.crypto().sha256(&Bytes::from_slice(env, &TEST_JOURNAL));
    (seal, image_id, journal_digest.into())
}

#[test]
fn test_verify_proof() {
    let (env, client) = setup_test();
    let (seal, image_id, journal_digest) = prepare_inputs(&env);

    assert_eq!(client.verify(&seal, &image_id, &journal_digest), ());
}

// ============================================================================
// BENCHMARKS - Gas Consumption Tracking
// ============================================================================

/// Prints full budget in a formatted way
fn print_budget(env: &Env, label: &str) {
    let budget = env.cost_estimate().budget();

    println!("\n========== BENCHMARK: {} ==========", label);
    budget.print();
    println!("==========================================\n");
}

#[test]
fn bench_verify() {
    let (env, client) = setup_test();
    let (seal, image_id, journal_digest) = prepare_inputs(&env);

    // Run verification
    assert_eq!(client.verify(&seal, &image_id, &journal_digest), ());

    // Print results
    print_budget(&env, "verify()");
}

#[test]
fn bench_verify_integrity() {
    let (env, client) = setup_test();
    let (seal, image_id, journal_digest) = prepare_inputs(&env);

    // Build receipt manually
    let claim = risc0_interface::ReceiptClaim::new(&env, image_id, journal_digest);
    let receipt = risc0_interface::Receipt {
        seal,
        claim_digest: claim.digest(&env),
    };

    // Run verification
    assert_eq!(client.verify_integrity(&receipt), ());

    // Print results
    print_budget(&env, "verify_integrity()");
}

#[test]
fn bench_receipt_claim_digest() {
    let (env, _client) = setup_test();
    let image_id = BytesN::from_array(&env, &TEST_IMAGE_ID);
    let journal_digest: BytesN<32> = env
        .crypto()
        .sha256(&Bytes::from_slice(&env, &TEST_JOURNAL))
        .into();

    // Build claim and compute digest
    let claim = risc0_interface::ReceiptClaim::new(&env, image_id, journal_digest);
    let _digest = claim.digest(&env);

    // Print results
    print_budget(&env, "ReceiptClaim::digest()");
}
