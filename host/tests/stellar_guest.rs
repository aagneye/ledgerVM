//! Runs the Stellar guest in the RISC Zero executor. The rules it applies are tested
//! in `crates/stellar-auth` and `crates/stellar-archive`. This shows that the guest
//! applies them too.

use ledger_vm_host::{check_ledgers, stellar_image_id};
use stellar_auth::Error;

#[path = "../../crates/stellar-archive/tests/real/mod.rs"]
mod real;

#[allow(dead_code)] // Only some of its functions are used here.
#[path = "../../crates/stellar-auth/tests/made_up/mod.rs"]
mod made_up;

/// Checks that the guest stops, and says why.
fn assert_refused(attack: &str, input: &[u8], refusal: Error) {
    let error = format!("{:#}", check_ledgers(input).unwrap_err());
    let expected = format!("evidence refused: {refusal:?}");
    assert!(error.contains(&expected), "{attack}: {error}");
}

#[test]
fn journals_real_ledgers() {
    for network in ["testnet", "pubnet"] {
        let (input, expected) = real::ledgers(network);
        let (journal, cycles) = check_ledgers(&input).unwrap();
        println!("{network}: {} bytes, {cycles} cycles", input.len());
        assert_eq!(hex::encode(journal.encode()), hex::encode(expected));
    }
}

#[test]
fn refuses_every_attack_on_real_evidence() {
    let (input, _) = real::ledgers("testnet");
    for attack in real::attacks(&input) {
        assert_refused(attack.name, &attack.input, attack.refusal);
    }
}

#[test]
fn refuses_a_key_that_anyone_can_sign_for() {
    // Signatures are checked by RISC Zero's version of the library in the guest, and by the
    // usual one elsewhere. Both have to be strict.
    let input = made_up::input_anyone_can_sign();
    assert_refused("a weak key", &input, Error::BadSignature);
}

#[test]
fn shows_who_signed_when_the_validators_are_invented() {
    // Nothing is wrong with this evidence, except that no such network exists. Whoever
    // uses a journal has to know the hash of the validators they trust.
    let (journal, _) = check_ledgers(&made_up::input(|_| ())).unwrap();
    let (_, real) = real::ledgers("testnet");
    let real = ledger_vm_core::Journal::decode(&real).unwrap();
    assert_eq!(journal.network_id, real.network_id);
    assert_ne!(journal.quorum_set_hash, real.quorum_set_hash);
}

#[test]
fn has_the_documented_image_id() {
    let documented = include_str!("../../methods/stellar-guest/IMAGE_ID");
    assert_eq!(stellar_image_id(), documented.trim());
}
