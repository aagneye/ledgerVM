//! Real ledgers of both networks, from the archive files to the journal.

mod real;

use ledger_vm_core::Journal;
use stellar_auth::{check, Error, Evidence};

#[test]
fn accepts_real_ledgers() {
    for network in ["testnet", "pubnet"] {
        let (input, journal) = real::ledgers(network);
        assert_eq!(check(&input), Ok(Journal::decode(&journal).unwrap()));
    }
}

#[test]
fn takes_no_more_votes_than_needed() {
    // Testnet: 2 of 3 validators. Mainnet: 7 of 10 organisations, with 2 of the 3
    // validators of each.
    for (network, needed) in [("testnet", 2), ("pubnet", 14)] {
        let (input, _) = real::ledgers(network);
        let evidence = Evidence::decode(&input).unwrap();
        assert_eq!(evidence.envelopes.len(), needed);
        for missing in 0..needed {
            let mut fewer = evidence.clone();
            fewer.envelopes.remove(missing);
            assert_eq!(check(&fewer.encode()), Err(Error::NoQuorum));
        }
    }
}

#[test]
fn refuses_every_attack_on_real_evidence() {
    for network in ["testnet", "pubnet"] {
        let (input, _) = real::ledgers(network);
        for attack in real::attacks(&input) {
            assert_eq!(
                check(&attack.input),
                Err(attack.refusal),
                "{network}: {}",
                attack.name
            );
        }
    }
}

#[test]
fn refuses_a_change_to_any_byte() {
    let (mut input, _) = real::ledgers("testnet");
    for at in 0..input.len() {
        input[at] ^= 1;
        assert!(check(&input).is_err(), "byte {at} can be changed");
        input[at] ^= 1;
    }
}
