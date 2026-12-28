//! What validators signed about the ledger after the last one.
//!
//! No validator signs a ledger header. For each new ledger, they agree on a value that
//! commits to a set of transactions, and that set commits to the hash of the ledger
//! before it. So the votes for one ledger vouch for the one before it, and through its
//! header for every earlier one.
//!
//! This checks final votes only. It does not replay how validators came to agree, and
//! so it is not a full check of the Stellar Consensus Protocol.

use std::collections::BTreeSet;

use ed25519_dalek::{Signature, VerifyingKey};
use stellar_xdr::{
    EnvelopeType, Limits, NodeId, PublicKey, ScpEnvelope, ScpQuorumSet, ScpStatement,
    ScpStatementPledges, StellarValue, StellarValueExt, Uint256, WriteXdr,
};

use crate::{read, sha256, Chain, Error, Evidence};

/// Stellar Core's limits for a quorum set.
const MAX_NESTING: u32 = 4;
const MAX_VALIDATORS: usize = 1000;

/// Checks that the validators in `evidence` are enough for its quorum set, that all of
/// them finalised the ledger after `chain`, and that this ledger was built on the last
/// one in `chain`. Returns the hash of the quorum set.
pub fn check_consensus(evidence: &Evidence, chain: &Chain) -> Result<[u8; 32], Error> {
    let quorum_set: ScpQuorumSet = read(&evidence.quorum_set, "quorum set")?;
    let quorum_set_hash = sha256(&evidence.quorum_set);
    let validators = validators(&quorum_set)?;

    let mut voters = BTreeSet::new();
    let mut value = None;
    for envelope in &evidence.envelopes {
        let ScpEnvelope {
            statement,
            signature,
        } = read(envelope, "SCP envelope")?;
        let ScpStatementPledges::Externalize(vote) = &statement.pledges else {
            return Err(Error::NotFinal);
        };
        if statement.slot_index != u64::from(chain.last) + 1 {
            return Err(Error::WrongSlot);
        }
        if vote.commit.counter == 0 || vote.n_h < vote.commit.counter {
            return Err(Error::Malformed("vote"));
        }
        // With this, the voters are a quorum by their own rules, not only by the ones
        // the host picked.
        if vote.commit_quorum_set_hash.0 != quorum_set_hash {
            return Err(Error::OtherQuorumSet);
        }
        if !validators.contains(&statement.node_id) {
            return Err(Error::UnknownValidator);
        }
        if voters.last() >= Some(&statement.node_id) {
            return Err(Error::VotesOutOfOrder);
        }
        if value.get_or_insert_with(|| vote.commit.value.clone()) != &vote.commit.value {
            return Err(Error::DifferentValues);
        }
        if !signed(&evidence.network_id, &statement, &signature.0) {
            return Err(Error::BadSignature);
        }
        voters.insert(statement.node_id);
    }
    if !satisfied(&quorum_set, &voters) {
        return Err(Error::NoQuorum);
    }

    let value = value.ok_or(Error::NoQuorum)?;
    let value: StellarValue = read(&value.0, "ledger value")?;
    if !matches!(value.ext, StellarValueExt::SignedMs(_)) {
        return Err(Error::UnsupportedValue);
    }
    if value.tx_set_hash.0 != sha256(&evidence.tx_set) {
        return Err(Error::WrongTransactionSet);
    }
    if parent(&evidence.tx_set)? != chain.last_hash {
        return Err(Error::WrongCheckpoint);
    }
    Ok(quorum_set_hash)
}

/// All validators in a quorum set that Stellar Core would accept
/// (`isQuorumSetSane` in its `QuorumSetUtils.cpp`).
fn validators(quorum_set: &ScpQuorumSet) -> Result<BTreeSet<NodeId>, Error> {
    fn collect(set: &ScpQuorumSet, depth: u32, all: &mut BTreeSet<NodeId>) -> bool {
        let members = set.validators.len() + set.inner_sets.len();
        depth <= MAX_NESTING
            && (1..=members).contains(&(set.threshold as usize))
            && set.validators.iter().all(|node| all.insert(node.clone()))
            && set
                .inner_sets
                .iter()
                .all(|set| collect(set, depth + 1, all))
    }
    let mut all = BTreeSet::new();
    if collect(quorum_set, 0, &mut all) && (1..=MAX_VALIDATORS).contains(&all.len()) {
        Ok(all)
    } else {
        Err(Error::BadQuorumSet)
    }
}

/// Whether enough members of `set` are among `voters`, or are sets that they satisfy.
fn satisfied(set: &ScpQuorumSet, voters: &BTreeSet<NodeId>) -> bool {
    let validators = set.validators.iter().filter(|node| voters.contains(node));
    let inner_sets = set.inner_sets.iter().filter(|set| satisfied(set, voters));
    validators.count() + inner_sets.count() >= set.threshold as usize
}

/// Whether the validator named in `statement` signed it, for this network.
fn signed(network_id: &[u8; 32], statement: &ScpStatement, signature: &[u8]) -> bool {
    let PublicKey::PublicKeyTypeEd25519(Uint256(key)) = &statement.node_id.0;
    let (Ok(key), Ok(signature), Ok(statement)) = (
        VerifyingKey::from_bytes(key),
        Signature::from_slice(signature),
        statement.to_xdr(Limits::none()),
    ) else {
        return false;
    };
    let kind = (EnvelopeType::Scp as i32).to_be_bytes();
    let message = [&network_id[..], &kind, &statement].concat();
    key.verify_strict(&message, &signature).is_ok()
}

/// The hash of the ledger that a transaction set was made for the next one of.
///
/// Its XDR starts with the number 1, for the only kind of `GeneralizedTransactionSet`
/// there is, and then has this hash. The rest is left unread: validators agreed on the
/// hash of these very bytes.
fn parent(tx_set: &[u8]) -> Result<[u8; 32], Error> {
    tx_set
        .strip_prefix(&[0, 0, 0, 1])
        .and_then(|rest| rest.first_chunk())
        .copied()
        .ok_or(Error::Malformed("transaction set"))
}
