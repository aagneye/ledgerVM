//! From archive files to the guest's input.

use std::{borrow::Cow, collections::BTreeMap, ops::RangeInclusive};

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use stellar_auth::{Evidence, Ledger};
use stellar_xdr::{Limits, NodeId, ScpEnvelope, ScpQuorumSet, ScpStatementPledges, WriteXdr};

use crate::Archive;

/// The guest's input for the ledgers in `range`: their headers and results, and just
/// enough votes for the ledger after them to satisfy `quorum_set`.
pub fn evidence(
    passphrase: &str,
    quorum_set: &ScpQuorumSet,
    archive: &Archive,
    range: RangeInclusive<u32>,
) -> Result<Vec<u8>> {
    let signed = range
        .end()
        .checked_add(1)
        .context("no ledger can come after the last one")?;
    let ledgers = range.map(|number| {
        let header = archive
            .headers
            .get(&number)
            .with_context(|| format!("the archive files do not have ledger {number}"))?;
        // Archives leave out the results of a ledger without transactions. If this was
        // not one, the guest refuses the empty results.
        let results = archive.results.get(&number).cloned().unwrap_or_default();
        Ok(Ledger {
            header: xdr(header)?,
            results: xdr(&results)?,
        })
    });
    let tx_set = archive.tx_sets.get(&signed).with_context(|| {
        format!("the archive files do not have the transactions of ledger {signed}")
    })?;
    let quorum_set_xdr = xdr(quorum_set)?;
    let votes = votes(archive, signed, &quorum_set_xdr);
    let voters = fewest(quorum_set, &votes)
        .with_context(|| format!("too few validators of this quorum set signed ledger {signed}"))?;
    let envelopes = votes
        .iter()
        .filter(|(node, _)| voters.contains(node))
        .map(|(_, envelope)| xdr(*envelope));

    let evidence = Evidence {
        network_id: Sha256::digest(passphrase).into(),
        quorum_set: quorum_set_xdr,
        tx_set: xdr(tx_set)?,
        envelopes: envelopes.collect::<Result<_>>()?,
        ledgers: ledgers.collect::<Result<_>>()?,
    };
    Ok(evidence.encode())
}

/// The final votes for a ledger, by validators that use this quorum set.
fn votes<'a>(
    archive: &'a Archive,
    ledger: u32,
    quorum_set: &[u8],
) -> BTreeMap<&'a NodeId, &'a ScpEnvelope> {
    let hash: [u8; 32] = Sha256::digest(quorum_set).into();
    let envelopes = archive.envelopes.get(&ledger).into_iter().flatten();
    envelopes
        .filter(|envelope| match &envelope.statement.pledges {
            ScpStatementPledges::Externalize(vote) => vote.commit_quorum_set_hash.0 == hash,
            _ => false,
        })
        .map(|envelope| (&envelope.statement.node_id, envelope))
        .collect()
}

/// The fewest voters that satisfy `set`, if there are enough.
fn fewest<'a>(
    set: &'a ScpQuorumSet,
    votes: &BTreeMap<&NodeId, &ScpEnvelope>,
) -> Option<Vec<&'a NodeId>> {
    let validators = set
        .validators
        .iter()
        .filter(|node| votes.contains_key(node));
    let inner_sets = set.inner_sets.iter().filter_map(|set| fewest(set, votes));
    let mut choices: Vec<_> = validators
        .map(|node| vec![node])
        .chain(inner_sets)
        .collect();
    choices.sort_by_key(Vec::len);
    let needed = set.threshold as usize;
    (choices.len() >= needed).then(|| choices[..needed].concat())
}

fn xdr(value: &impl WriteXdr) -> Result<Cow<'static, [u8]>> {
    Ok(value.to_xdr(Limits::none())?.into())
}
