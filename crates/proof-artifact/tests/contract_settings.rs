//! The verifier contract has its RISC Zero settings compiled in. They must be the settings
//! of the release that makes our proofs.

use proof_artifact::SELECTOR;
use risc0_groth16::VerifyingKeyJson;
use risc0_zkvm::{
    sha::{Digest, Digestible},
    Groth16ReceiptVerifierParameters,
};
use serde_json::{json, Value};

fn settings_file() -> Value {
    let file = include_str!("../../../contracts/groth16-verifier/parameters.json");
    serde_json::from_str(file).unwrap()
}

/// The contract's settings, read with RISC Zero's own code.
fn contract_settings(file: &Value) -> Groth16ReceiptVerifierParameters {
    let bytes = |name: &str| hex::decode(file[name].as_str().unwrap()).unwrap();
    let digest = |bytes: Vec<u8>| Digest::try_from(bytes).unwrap();
    // The contract writes this value the other way round.
    let mut control_id = bytes("bn254_control_id");
    control_id.reverse();

    let key = &file["verification_key"];
    let g1 = |point: &Value| json!([point["x"], point["y"]]);
    let g2 = |name: &str| {
        let point = &key[name];
        json!([[point["x2"], point["x1"]], [point["y2"], point["y1"]]])
    };
    let ic: Vec<Value> = key["IC"].as_array().unwrap().iter().map(g1).collect();
    let key: VerifyingKeyJson = serde_json::from_value(json!({
        "protocol": "groth16",
        "curve": "bn128",
        "nPublic": 5,
        "vk_alpha_1": g1(&key["alpha"]),
        "vk_beta_2": g2("beta"),
        "vk_gamma_2": g2("gamma"),
        "vk_delta_2": g2("delta"),
        "vk_alphabeta_12": [],
        "IC": ic,
    }))
    .unwrap();

    Groth16ReceiptVerifierParameters {
        control_root: digest(bytes("control_root")),
        bn254_control_id: digest(control_id),
        verifying_key: key.verifying_key().unwrap(),
    }
}

#[test]
fn the_contract_has_our_release_s_settings() {
    let file = settings_file();
    let ours = Groth16ReceiptVerifierParameters::default();
    let contract = contract_settings(&file);

    assert_eq!(file["version"], risc0_zkvm::VERSION);
    assert_eq!(contract.control_root, ours.control_root);
    assert_eq!(contract.bn254_control_id, ours.bn254_control_id);
    let key = |settings: &Groth16ReceiptVerifierParameters| settings.verifying_key.digest();
    assert_eq!(key(&contract), key(&ours));
    // The digest of them all begins with the selector.
    assert_eq!(contract.digest().as_bytes()[..4], SELECTOR);
}

/// RISC Zero's source has the control ID the other way round. Copied from there as it is, it
/// must not pass for the right one.
#[test]
fn a_control_id_in_the_wrong_byte_order_is_noticed() {
    let mut file = settings_file();
    let control_id = Groth16ReceiptVerifierParameters::default().bn254_control_id;
    let reversed: Vec<u8> = control_id.as_bytes().iter().rev().copied().collect();
    assert_eq!(file["bn254_control_id"], hex::encode(reversed));

    file["bn254_control_id"] = json!(hex::encode(control_id));
    let wrong = contract_settings(&file);
    assert_ne!(wrong.bn254_control_id, control_id);
    assert_ne!(wrong.digest().as_bytes()[..4], SELECTOR);
}
