//! Whose signatures are enough on mainnet, tried with real ones: all 30 validators signed
//! the ledger after those in `test-data/pubnet`. Counting signatures is not the rule.

#[allow(dead_code)] // Only some of its functions are used here.
mod real;

use std::{collections::BTreeMap, fs, path::Path};

use sha2::{Digest, Sha256};
use stellar_archive::records;
use stellar_auth::{check, Error, Evidence};
use stellar_xdr::{
    Limits, NodeId, ReadXdr, ScpHistoryEntry, ScpHistoryEntryV0, ScpQuorumSet, ScpStatementPledges,
    WriteXdr,
};

/// The hash of mainnet's quorum set, as `docs/trust-model.md` has it.
const APPROVED: &str = "040355b75766e6799d1ef69ce03f114530a06d922dd64b5e885da907a453841d";

fn repository() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The mainnet quorum set in `quorum-sets/`.
fn quorum_set() -> ScpQuorumSet {
    let json = fs::read_to_string(repository().join("quorum-sets/pubnet.json")).unwrap();
    serde_json::from_str(&json).unwrap()
}

fn hash(quorum_set: &ScpQuorumSet) -> String {
    hex::encode(Sha256::digest(quorum_set.to_xdr(Limits::none()).unwrap()))
}

/// What the archive has about the signed ledger: quorum sets, and every message.
fn messages() -> ScpHistoryEntryV0 {
    let file = fs::read(repository().join("test-data/pubnet/scp.xdr")).unwrap();
    let records = records(&file).unwrap();
    assert_eq!(records.len(), 1);
    let ScpHistoryEntry::V0(entry) = ScpHistoryEntry::from_xdr(records[0], Limits::none()).unwrap();
    entry
}

/// The final vote of every validator, as the archive has it.
fn votes() -> BTreeMap<NodeId, Vec<u8>> {
    let messages = messages().ledger_messages.messages.to_vec();
    messages
        .into_iter()
        .filter(|message| {
            matches!(&message.statement.pledges, ScpStatementPledges::Externalize(vote)
                if hex::encode(vote.commit_quorum_set_hash.0) == APPROVED)
        })
        .map(|message| {
            let xdr = message.to_xdr(Limits::none()).unwrap();
            (message.statement.node_id, xdr)
        })
        .collect()
}

#[test]
fn is_seven_of_ten_organisations_with_two_of_three_validators_each() {
    let set = quorum_set();
    assert_eq!((set.threshold, set.validators.len()), (7, 0));
    assert_eq!(set.inner_sets.len(), 10);
    for organisation in set.inner_sets.iter() {
        assert_eq!(organisation.threshold, 2);
        assert_eq!(organisation.validators.len(), 3);
        assert_eq!(organisation.inner_sets.len(), 0);
    }
    assert_eq!(hash(&set), APPROVED);
}

#[test]
fn is_the_one_that_all_thirty_validators_signed_under() {
    // The archive keeps the quorum sets that votes name only by their hash.
    let archived = messages().quorum_sets.to_vec();
    let named = archived.iter().find(|set| hash(set) == APPROVED);
    assert_eq!(named, Some(&quorum_set()));
    let set = quorum_set();
    let mut listed = set.inner_sets.iter().flat_map(|set| set.validators.iter());
    let votes = votes();
    assert_eq!(votes.len(), 30);
    assert!(listed.all(|validator| votes.contains_key(validator)));
}

#[test]
fn counts_organisations_and_not_signatures() {
    let set = quorum_set();
    let votes = votes();
    let (input, _) = real::ledgers("pubnet");
    // How many validators of each organisation vote.
    let cases = [
        ([2, 2, 2, 2, 2, 2, 2, 0, 0, 0], true, "the fewest: 14 votes"),
        ([0, 0, 0, 2, 2, 2, 2, 2, 2, 2], true, "any seven will do"),
        ([3, 3, 3, 3, 3, 3, 3, 3, 3, 3], true, "all 30"),
        ([2, 2, 2, 2, 2, 2, 1, 1, 1, 1], false, "16 votes"),
        ([3, 3, 3, 3, 3, 3, 0, 0, 0, 0], false, "18 votes"),
        ([3, 3, 3, 3, 3, 3, 1, 1, 1, 1], false, "22 votes, the most"),
        ([1, 1, 1, 1, 1, 1, 1, 1, 1, 1], false, "one vote each"),
    ];
    for (voting, enough, name) in cases {
        let organisations = set.inner_sets.iter().zip(voting);
        let mut voters: Vec<_> = organisations
            .flat_map(|(organisation, voting)| organisation.validators.iter().take(voting))
            .collect();
        voters.sort();
        let mut evidence = Evidence::decode(&input).unwrap();
        evidence.envelopes = voters.iter().map(|node| (&votes[*node]).into()).collect();
        match check(&evidence.encode()) {
            Ok(journal) => {
                assert!(enough, "{name}");
                assert_eq!(hex::encode(journal.quorum_set_hash), APPROVED);
            }
            Err(error) => assert!(!enough && error == Error::NoQuorum, "{name}: {error:?}"),
        }
    }
}
