//! A ledger that never existed, signed by validators invented here. Stellar's real
//! validators cannot be made to sign something wrong, so the rules about what they
//! signed are tested with these.

use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use stellar_auth::{Evidence, Ledger, PROTOCOL};
use stellar_xdr::{
    EnvelopeType, Hash, LedgerCloseValueSignature, LedgerHeader, Limits, NodeId, PublicKey,
    ReadXdr, ScpBallot, ScpEnvelope, ScpQuorumSet, ScpStatement, ScpStatementExternalize,
    ScpStatementPledges, StellarValue, StellarValueExt, StellarValueSignedMsValue, Uint256,
    WriteXdr,
};

/// The number of the invented ledger.
pub const LEDGER: u32 = 41;

/// The XDR of a transaction result set without transactions.
const NO_RESULTS: &[u8] = &[0, 0, 0, 0];

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn xdr(value: &impl WriteXdr) -> Vec<u8> {
    value.to_xdr(Limits::none()).unwrap()
}

fn key(number: u8) -> SigningKey {
    SigningKey::from_bytes(&[number; 32])
}

/// One of 200 invented validators.
pub fn node(number: u8) -> NodeId {
    let key = key(number).verifying_key().to_bytes();
    NodeId(PublicKey::PublicKeyTypeEd25519(Uint256(key)))
}

/// A transaction set without transactions, on top of the ledger with this hash.
pub fn tx_set_on(parent: [u8; 32]) -> Vec<u8> {
    [&[0, 0, 0, 1][..], &parent, &[0, 0, 0, 0]].concat()
}

/// What the invented validators say, before they sign it.
pub struct Votes {
    pub network_id: [u8; 32],
    pub quorum_set: ScpQuorumSet,
    pub tx_set: Vec<u8>,
    /// The value all of them vote for.
    pub value: StellarValue,
    pub statements: Vec<ScpStatement>,
}

impl Votes {
    /// Makes the vote of one validator say something else.
    pub fn change(&mut self, voter: usize, change: impl FnOnce(&mut ScpStatementExternalize)) {
        match &mut self.statements[voter].pledges {
            ScpStatementPledges::Externalize(vote) => change(vote),
            other => panic!("not a final vote: {other:?}"),
        }
    }

    /// Makes all of them vote for this transaction set.
    pub fn vote_for_tx_set(&mut self, tx_set: Vec<u8>) {
        self.value.tx_set_hash = Hash(sha256(&tx_set));
        self.tx_set = tx_set;
        self.vote_for_value();
    }

    /// Makes all of them vote for `self.value`.
    pub fn vote_for_value(&mut self) {
        let value = xdr(&self.value);
        for voter in 0..self.statements.len() {
            self.change(voter, |vote| {
                vote.commit.value = value.clone().try_into().unwrap()
            });
        }
    }
}

/// The header of the invented ledger.
pub fn header() -> Vec<u8> {
    xdr(&LedgerHeader {
        ledger_version: PROTOCOL,
        tx_set_result_hash: Hash(sha256(NO_RESULTS)),
        ledger_seq: LEDGER,
        ..Default::default()
    })
}

/// The guest's input about the invented ledger, on the test network: two of its three
/// validators vote for the next one. `change` can make them say something else, which
/// they then properly sign.
pub fn input(change: impl FnOnce(&mut Votes)) -> Vec<u8> {
    let mut validators = vec![node(1), node(2), node(3)];
    validators.sort();
    let quorum_set = ScpQuorumSet {
        threshold: 2,
        validators: validators.clone().try_into().unwrap(),
        inner_sets: Default::default(),
    };
    let statement = |node_id| ScpStatement {
        node_id,
        slot_index: u64::from(LEDGER) + 1,
        pledges: ScpStatementPledges::Externalize(ScpStatementExternalize {
            commit: ScpBallot {
                counter: 1,
                value: Default::default(),
            },
            n_h: 1,
            commit_quorum_set_hash: Hash(sha256(&xdr(&quorum_set))),
        }),
    };
    let mut votes = Votes {
        network_id: sha256(stellar_auth::TESTNET.as_bytes()),
        statements: validators.into_iter().take(2).map(statement).collect(),
        quorum_set,
        tx_set: vec![],
        value: StellarValue {
            ext: StellarValueExt::SignedMs(StellarValueSignedMsValue {
                lc_value_signature: LedgerCloseValueSignature::default(),
                ..Default::default()
            }),
            ..Default::default()
        },
    };
    votes.vote_for_tx_set(tx_set_on(sha256(&header())));
    change(&mut votes);

    let sign = |statement: &ScpStatement| {
        let signer = (0..200).find(|&n| node(n) == statement.node_id).unwrap();
        let message = [
            &votes.network_id[..],
            &(EnvelopeType::Scp as i32).to_be_bytes(),
            &xdr(statement),
        ]
        .concat();
        let signature = key(signer).sign(&message).to_bytes().to_vec();
        xdr(&ScpEnvelope {
            statement: statement.clone(),
            signature: signature.try_into().unwrap(),
        })
    };
    Evidence {
        network_id: votes.network_id,
        quorum_set: xdr(&votes.quorum_set).into(),
        tx_set: votes.tx_set.clone().into(),
        envelopes: votes.statements.iter().map(|s| sign(s).into()).collect(),
        ledgers: vec![Ledger {
            header: header().into(),
            results: NO_RESULTS.into(),
        }],
    }
    .encode()
}

/// The same, but the key of one voter is a point of small order. The signature here holds
/// for every message under that key, unless the check is strict.
pub fn input_anyone_can_sign() -> Vec<u8> {
    let mut weak = [0; 32];
    weak[0] = 1;
    let node = NodeId(PublicKey::PublicKeyTypeEd25519(Uint256(weak)));
    let input = input(|votes| {
        let mut validators = votes.quorum_set.validators.to_vec();
        validators[0] = node.clone();
        votes.quorum_set.validators = validators.try_into().unwrap();
        let hash = Hash(sha256(&xdr(&votes.quorum_set)));
        for voter in 0..2 {
            votes.change(voter, |vote| vote.commit_quorum_set_hash = hash.clone());
        }
    });
    let mut evidence = Evidence::decode(&input).unwrap();
    let mut envelope = ScpEnvelope::from_xdr(&evidence.envelopes[0], Limits::none()).unwrap();
    envelope.statement.node_id = node;
    envelope.signature = [weak, [0; 32]].concat().try_into().unwrap();
    evidence.envelopes[0] = xdr(&envelope).into();
    evidence.encode()
}
