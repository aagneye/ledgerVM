//! The rules about what validators signed, with validators invented here.

mod made_up;

use made_up::{header, input, input_anyone_can_sign, node, sha256, tx_set_on, xdr, LEDGER};
use stellar_auth::{check, Error, Evidence};
use stellar_xdr::{
    Hash, NodeId, PublicKey, ScpBallot, ScpNomination, ScpQuorumSet, ScpStatementConfirm,
    ScpStatementPledges, ScpStatementPrepare, StellarValueExt, Uint256,
};

#[test]
fn accepts_enough_votes_and_says_whose_they_are() {
    let mut quorum_set = None;
    let input = input(|votes| quorum_set = Some(votes.quorum_set.clone()));
    let journal = check(&input).unwrap();
    assert_eq!(journal.network_id, sha256(stellar_auth::TESTNET.as_bytes()));
    // Validators invented by anyone pass every check. Only this hash gives them away.
    assert_eq!(journal.quorum_set_hash, sha256(&xdr(&quorum_set.unwrap())));
    assert_eq!(journal.checkpoint_id, sha256(&header()));
    assert_eq!((journal.start_ledger, journal.end_ledger), (LEDGER, LEDGER));
}

#[test]
fn accepts_more_votes_than_needed() {
    let all = input(|votes| {
        let mut third = votes.statements[0].clone();
        third.node_id = votes.quorum_set.validators[2].clone();
        votes.statements.push(third);
    });
    assert_eq!(check(&all), check(&input(|_| ())));
}

#[test]
fn refuses_too_few_votes() {
    let one = input(|votes| votes.statements.truncate(1));
    assert_eq!(check(&one), Err(Error::NoQuorum));
    let none = input(|votes| votes.statements.clear());
    assert_eq!(check(&none), Err(Error::NoQuorum));
}

#[test]
fn refuses_a_vote_counted_twice() {
    let twice = input(|votes| votes.statements[1] = votes.statements[0].clone());
    assert_eq!(check(&twice), Err(Error::VotesOutOfOrder));
    let reversed = input(|votes| votes.statements.reverse());
    assert_eq!(check(&reversed), Err(Error::VotesOutOfOrder));
}

#[test]
fn refuses_the_vote_of_a_stranger() {
    let stranger = input(|votes| {
        votes.statements[1].node_id = node(9);
        votes.statements.sort_by(|a, b| a.node_id.cmp(&b.node_id));
    });
    assert_eq!(check(&stranger), Err(Error::UnknownValidator));
}

#[test]
fn refuses_a_signature_that_does_not_hold() {
    let input = input(|_| ());
    // The signature is the last 64 bytes.
    for from_the_end in [64, 1] {
        let mut evidence = Evidence::decode(&input).unwrap();
        let envelope = evidence.envelopes[1].to_mut();
        let at = envelope.len() - from_the_end;
        envelope[at] ^= 1;
        assert_eq!(check(&evidence.encode()), Err(Error::BadSignature));
    }
}

#[test]
fn refuses_a_key_that_anyone_can_sign_for() {
    assert_eq!(check(&input_anyone_can_sign()), Err(Error::BadSignature));
}

#[test]
fn refuses_a_vote_on_another_network() {
    // Signed for the public network, handed over as the test network, and back.
    let networks = [stellar_auth::PUBLIC, stellar_auth::TESTNET];
    let [public, testnet] = networks.map(|passphrase| sha256(passphrase.as_bytes()));
    for (signed, claimed) in [(public, testnet), (testnet, public)] {
        let input = input(|votes| votes.network_id = signed);
        let mut evidence = Evidence::decode(&input).unwrap();
        assert_eq!(check(&input).unwrap().network_id, signed);
        evidence.network_id = claimed;
        assert_eq!(check(&evidence.encode()), Err(Error::BadSignature));
    }
}

#[test]
fn refuses_a_network_it_does_not_know() {
    let input = input(|votes| votes.network_id = sha256(b"My Own Network"));
    assert_eq!(check(&input), Err(Error::UnknownNetwork));
}

#[test]
fn refuses_a_vote_about_another_ledger() {
    for slot in [LEDGER, LEDGER + 2] {
        let input = input(|votes| votes.statements[1].slot_index = slot.into());
        assert_eq!(check(&input), Err(Error::WrongSlot));
    }
}

#[test]
fn refuses_votes_for_different_values() {
    let input = input(|votes| {
        votes.value.close_time.0 += 1;
        let other = xdr(&votes.value);
        votes.change(1, |vote| {
            vote.commit.value = other.try_into().unwrap();
        });
    });
    assert_eq!(check(&input), Err(Error::DifferentValues));
}

#[test]
fn refuses_votes_that_are_not_final() {
    // Since protocol 28 a validator may prepare a transaction set it has not checked.
    let ballot = |votes: &mut made_up::Votes| ScpBallot {
        counter: 1,
        value: xdr(&votes.value).try_into().unwrap(),
    };
    let not_final: [fn(ScpBallot, Hash) -> ScpStatementPledges; 3] = [
        |ballot, quorum_set_hash| {
            ScpStatementPledges::Prepare(ScpStatementPrepare {
                quorum_set_hash,
                ballot,
                n_c: 1,
                n_h: 1,
                ..Default::default()
            })
        },
        |ballot, quorum_set_hash| {
            ScpStatementPledges::Confirm(ScpStatementConfirm {
                ballot,
                n_prepared: 1,
                n_commit: 1,
                n_h: 1,
                quorum_set_hash,
            })
        },
        |ballot, quorum_set_hash| {
            ScpStatementPledges::Nominate(ScpNomination {
                quorum_set_hash,
                votes: vec![ballot.value].try_into().unwrap(),
                ..Default::default()
            })
        },
    ];
    for pledges in not_final {
        let input = input(|votes| {
            let hash = Hash(sha256(&xdr(&votes.quorum_set)));
            votes.statements[1].pledges = pledges(ballot(votes), hash);
        });
        assert_eq!(check(&input), Err(Error::NotFinal));
    }
}

#[test]
fn refuses_ballot_numbers_stellar_core_refuses() {
    for (commit, highest) in [(0, 0), (0, 1), (2, 1)] {
        let input = input(|votes| {
            votes.change(1, |vote| {
                vote.commit.counter = commit;
                vote.n_h = highest;
            })
        });
        assert_eq!(check(&input), Err(Error::Malformed("vote")));
    }
}

#[test]
fn refuses_votes_under_another_quorum_set() {
    // The validators are changing their quorum set, and one of them already has.
    let input = input(|votes| {
        votes.change(1, |vote| vote.commit_quorum_set_hash = Hash([5; 32]));
    });
    assert_eq!(check(&input), Err(Error::OtherQuorumSet));
}

#[test]
fn refuses_a_quorum_set_made_easier() {
    // The same validators, but now one vote would be enough.
    let input = input(|votes| {
        votes.quorum_set.threshold = 1;
        votes.statements.truncate(1);
    });
    assert_eq!(check(&input), Err(Error::OtherQuorumSet));
}

#[test]
fn refuses_quorum_sets_stellar_core_refuses() {
    let set = |threshold, validators: Vec<u8>, inner_sets: Vec<ScpQuorumSet>| ScpQuorumSet {
        threshold,
        validators: validators
            .into_iter()
            .map(node)
            .collect::<Vec<_>>()
            .try_into()
            .unwrap(),
        inner_sets: inner_sets.try_into().unwrap(),
    };
    let nested = |levels| (0..levels).fold(set(1, vec![1], vec![]), |s, _| set(1, vec![], vec![s]));
    let crowd = |size: u16| {
        let node = |number: u16| {
            let mut key = [0; 32];
            key[..2].copy_from_slice(&number.to_be_bytes());
            NodeId(PublicKey::PublicKeyTypeEd25519(Uint256(key)))
        };
        ScpQuorumSet {
            threshold: 1,
            validators: (0..size).map(node).collect::<Vec<_>>().try_into().unwrap(),
            inner_sets: Default::default(),
        }
    };
    let refused = [
        ("nobody", set(0, vec![], vec![])),
        ("no votes needed", set(0, vec![1, 2, 3], vec![])),
        ("more votes than validators", set(4, vec![1, 2, 3], vec![])),
        ("listed twice", set(2, vec![1, 1, 2], vec![])),
        (
            "listed again further in",
            set(2, vec![1], vec![set(1, vec![1, 2], vec![])]),
        ),
        (
            "no votes needed further in",
            set(2, vec![1], vec![set(0, vec![2, 3], vec![])]),
        ),
        ("nested too deep", nested(5)),
        ("too many validators", crowd(1001)),
    ];
    for (why, quorum_set) in refused {
        let input = input(|votes| votes.quorum_set = quorum_set);
        assert_eq!(check(&input), Err(Error::BadQuorumSet), "{why}");
    }
    // At the limits it is accepted, but nobody voted under it.
    for quorum_set in [nested(4), crowd(1000)] {
        let input = input(|votes| votes.quorum_set = quorum_set);
        assert_eq!(check(&input), Err(Error::OtherQuorumSet));
    }
}

#[test]
fn refuses_another_transaction_set() {
    let input = input(|votes| votes.tx_set = tx_set_on([6; 32]));
    assert_eq!(check(&input), Err(Error::WrongTransactionSet));
}

#[test]
fn refuses_a_ledger_that_is_not_the_parent_of_the_signed_one() {
    let input = input(|votes| votes.vote_for_tx_set(tx_set_on([6; 32])));
    assert_eq!(check(&input), Err(Error::WrongCheckpoint));
}

#[test]
fn refuses_a_transaction_set_of_another_kind() {
    let parent = sha256(&header());
    let mut version_2 = tx_set_on(parent);
    version_2[3] = 2;
    let old_kind = [&parent[..], &[0; 4]].concat();
    for tx_set in [
        version_2,
        old_kind,
        vec![],
        tx_set_on(parent)[..35].to_vec(),
    ] {
        let input = input(|votes| votes.vote_for_tx_set(tx_set));
        assert_eq!(check(&input), Err(Error::Malformed("transaction set")));
    }
}

#[test]
fn refuses_a_value_without_a_transaction_set() {
    // "EmptyTxSetMs" closes a ledger without one. No real case was seen, so none is
    // accepted. The others belong to older protocols.
    for ext in [
        StellarValueExt::Basic,
        StellarValueExt::Signed(Default::default()),
        StellarValueExt::EmptyTxSet(Default::default()),
        StellarValueExt::EmptyTxSetMs(Default::default()),
    ] {
        let input = input(|votes| {
            votes.value.ext = ext;
            votes.vote_for_value();
        });
        assert_eq!(check(&input), Err(Error::UnsupportedValue));
    }
}

#[test]
fn refuses_a_value_that_is_not_one() {
    let input = input(|votes| {
        for voter in 0..2 {
            votes.change(voter, |vote| {
                vote.commit.value = vec![1, 2, 3].try_into().unwrap();
            });
        }
    });
    assert_eq!(check(&input), Err(Error::Malformed("ledger value")));
}
