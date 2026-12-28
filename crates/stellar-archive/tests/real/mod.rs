//! The real ledgers in `test-data/`, and what a cheat could do to them.

use std::{fs, path::PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};
use stellar_archive::{evidence, Archive};
use stellar_auth::{Error, Evidence};
use stellar_xdr::{
    Hash, LedgerHeader, Limits, ReadXdr, ScpEnvelope, ScpQuorumSet, ScpStatementPledges,
    StellarValue, WriteXdr,
};

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .find(|folder| folder.join("test-data").is_dir())
        .expect("inside the repository")
        .to_owned()
}

fn json(path: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(repository().join(path)).unwrap()).unwrap()
}

/// The guest's input for the ledgers of `network` ("testnet" or "pubnet"), and the
/// journal it must give, which another implementation computed.
pub fn ledgers(network: &str) -> (Vec<u8>, Vec<u8>) {
    let passphrase = match network {
        "testnet" => stellar_auth::TESTNET,
        _ => stellar_auth::PUBLIC,
    };
    let expected = json(&format!("test-data/{network}/journal.json"));
    let ledger = |field: &str| u32::try_from(expected[field].as_u64().unwrap()).unwrap();
    let input = evidence(
        passphrase,
        &serde_json::from_value(json(&format!("quorum-sets/{network}.json"))).unwrap(),
        &Archive::open(&repository().join("test-data").join(network)).unwrap(),
        ledger("start_ledger")..=ledger("end_ledger"),
    )
    .unwrap();
    let journal = hex::decode(expected["journal"].as_str().unwrap()).unwrap();
    (input, journal)
}

/// Evidence that was tampered with, and why it must be refused.
pub struct Attack {
    pub name: &'static str,
    pub input: Vec<u8>,
    pub refusal: Error,
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Decodes the XDR in `bytes`, changes it and encodes it again.
fn change<T: ReadXdr + WriteXdr>(bytes: &mut Vec<u8>, change: impl FnOnce(&mut T)) {
    let mut value = T::from_xdr(&*bytes, Limits::none()).unwrap();
    change(&mut value);
    *bytes = value.to_xdr(Limits::none()).unwrap();
}

/// Makes the validators' votes say something else. Nobody can sign that for them.
fn change_votes(evidence: &mut Evidence, change_value: impl Fn(&mut StellarValue)) {
    for envelope in &mut evidence.envelopes {
        change(envelope.to_mut(), |envelope: &mut ScpEnvelope| {
            let ScpStatementPledges::Externalize(vote) = &mut envelope.statement.pledges else {
                panic!("not a final vote");
            };
            let mut value = vote.commit.value.to_vec();
            change(&mut value, &change_value);
            vote.commit.value = value.try_into().unwrap();
        });
    }
}

/// Changes the results of the second ledger, and then its header and all later ones, so
/// that they fit together again. Returns the hash the last ledger has now.
fn rewrite_history(evidence: &mut Evidence) -> [u8; 32] {
    evidence.ledgers[1].results.to_mut()[40] ^= 1;
    let mut parent = None;
    for ledger in &mut evidence.ledgers {
        let results = sha256(&ledger.results);
        change(ledger.header.to_mut(), |header: &mut LedgerHeader| {
            header.tx_set_result_hash = Hash(results);
            if let Some(parent) = parent {
                header.previous_ledger_hash = Hash(parent);
            }
        });
        parent = Some(sha256(&ledger.header));
    }
    parent.unwrap()
}

/// What a cheat could do to real evidence. The input must have four ledgers.
pub fn attacks(input: &[u8]) -> Vec<Attack> {
    let evidence = Evidence::decode(input).unwrap();
    let numbers: Vec<u32> = evidence
        .ledgers
        .iter()
        .map(|ledger| {
            let header = LedgerHeader::from_xdr(&ledger.header, Limits::none()).unwrap();
            header.ledger_seq
        })
        .collect();
    let attack = |name, refusal, tamper: &dyn Fn(&mut Evidence)| {
        let mut evidence = evidence.clone();
        tamper(&mut evidence);
        let input = evidence.encode();
        Attack {
            name,
            input,
            refusal,
        }
    };
    let mut attacks = vec![
        attack(
            "one bit of a result is changed",
            Error::WrongResults(numbers[1]),
            &|evidence| evidence.ledgers[1].results.to_mut()[40] ^= 1,
        ),
        attack(
            "the results of a ledger are left out",
            Error::WrongResults(numbers[2]),
            &|evidence| evidence.ledgers[2].results = vec![0; 4].into(),
        ),
        attack(
            "results come with the ledger number the archive puts in front",
            Error::WrongResults(numbers[0]),
            &|evidence| {
                let record = [&numbers[0].to_be_bytes(), &*evidence.ledgers[0].results].concat();
                evidence.ledgers[0].results = record.into();
            },
        ),
        attack(
            "a header is changed",
            Error::BrokenChain(numbers[2]),
            &|evidence| {
                change(
                    evidence.ledgers[1].header.to_mut(),
                    |h: &mut LedgerHeader| h.fee_pool += 1,
                )
            },
        ),
        attack(
            "a ledger in the middle is left out",
            Error::BrokenChain(numbers[2]),
            &|evidence| drop(evidence.ledgers.remove(1)),
        ),
        attack(
            "two ledgers are swapped",
            Error::BrokenChain(numbers[2]),
            &|evidence| evidence.ledgers.swap(1, 2),
        ),
        attack("the last ledger is left out", Error::WrongSlot, &|e| {
            drop(e.ledgers.pop())
        }),
        attack("there are no ledgers", Error::NoLedgers, &|evidence| {
            evidence.ledgers.clear()
        }),
        attack(
            "results and all later headers are rewritten",
            Error::WrongCheckpoint,
            &|evidence| {
                rewrite_history(evidence);
            },
        ),
        attack(
            "the transaction set is rewritten to match them",
            Error::WrongTransactionSet,
            &|evidence| {
                let parent = rewrite_history(evidence);
                evidence.tx_set.to_mut()[4..36].copy_from_slice(&parent);
            },
        ),
        attack(
            "the votes are rewritten to match that, but not signed again",
            Error::BadSignature,
            &|evidence| {
                let parent = rewrite_history(evidence);
                evidence.tx_set.to_mut()[4..36].copy_from_slice(&parent);
                let hash = Hash(sha256(&evidence.tx_set));
                change_votes(evidence, |value| value.tx_set_hash = hash.clone());
            },
        ),
        attack("a signature is changed", Error::BadSignature, &|evidence| {
            *evidence.envelopes[0].to_mut().last_mut().unwrap() ^= 1
        }),
        attack("a vote is missing", Error::NoQuorum, &|evidence| {
            drop(evidence.envelopes.pop())
        }),
        attack("there are no votes", Error::NoQuorum, &|evidence| {
            evidence.envelopes.clear()
        }),
        attack(
            "a vote stands in for a missing one",
            Error::VotesOutOfOrder,
            &|evidence| evidence.envelopes[1] = evidence.envelopes[0].clone(),
        ),
        attack(
            "one vote is made enough",
            Error::OtherQuorumSet,
            &|evidence| {
                evidence.envelopes.truncate(1);
                change(evidence.quorum_set.to_mut(), |set: &mut ScpQuorumSet| {
                    set.threshold = 1
                });
            },
        ),
        attack(
            "one byte of the quorum set is changed",
            Error::OtherQuorumSet,
            // The end of the last validator's key: after it comes the number of sets
            // inside this one, which is zero.
            &|evidence| {
                let at = evidence.quorum_set.len() - 5;
                evidence.quorum_set.to_mut()[at] ^= 1;
            },
        ),
        attack(
            "one byte of the network ID is changed",
            Error::UnknownNetwork,
            &|evidence| evidence.network_id[31] ^= 1,
        ),
        attack(
            "the ledgers are passed off as those of the other network",
            Error::BadSignature,
            &|evidence| {
                let others = [stellar_auth::PUBLIC, stellar_auth::TESTNET]
                    .map(|passphrase| sha256(passphrase.as_bytes()));
                let other = others.into_iter().find(|id| *id != evidence.network_id);
                evidence.network_id = other.unwrap();
            },
        ),
        attack(
            "one byte of the transaction set is changed",
            Error::WrongTransactionSet,
            &|evidence| *evidence.tx_set.to_mut().last_mut().unwrap() ^= 1,
        ),
    ];
    attacks.push(Attack {
        name: "a byte is left over",
        input: [input, &[0]].concat(),
        refusal: Error::TrailingBytes,
    });
    attacks.push(Attack {
        name: "the last byte is missing",
        input: input[..input.len() - 1].to_vec(),
        refusal: Error::Truncated,
    });
    attacks
}
