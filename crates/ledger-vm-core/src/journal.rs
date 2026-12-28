//! What the Stellar guest publishes.

/// What a proof of the Stellar guest says: these ledgers follow each other on this
/// network, and validators who satisfy this quorum set vouch for the last one.
///
/// Encoded in [`Journal::LENGTH`] bytes, with no gaps and every number big-endian:
///
/// | Bytes | Field |
/// |---|---|
/// | 0 to 3 | version of this format, [`Journal::VERSION`] |
/// | 4 to 35 | `network_id` |
/// | 36 to 67 | `quorum_set_hash` |
/// | 68 to 99 | `checkpoint_id` |
/// | 100 to 103 | `start_ledger` |
/// | 104 to 107 | `end_ledger` |
///
/// The guest does not judge the quorum set. Whoever uses a journal has to compare
/// `network_id` and `quorum_set_hash` with values they approved: anyone can invent
/// validators and have them sign ledgers that never existed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Journal {
    /// SHA-256 of the network's passphrase.
    pub network_id: [u8; 32],
    /// SHA-256 of the XDR `SCPQuorumSet` whose validators signed.
    pub quorum_set_hash: [u8; 32],
    /// The hash of ledger `end_ledger`. Through it, the validators' signatures cover
    /// every ledger in the range.
    pub checkpoint_id: [u8; 32],
    pub start_ledger: u32,
    /// The last ledger, which is in the range too.
    pub end_ledger: u32,
}

/// Why bytes are not a journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JournalError {
    /// Not exactly [`Journal::LENGTH`] bytes.
    Length,
    /// Written in another version of the format.
    Version,
}

impl Journal {
    pub const VERSION: u32 = 1;
    pub const LENGTH: usize = 108;

    pub fn encode(&self) -> [u8; Self::LENGTH] {
        let mut bytes = [0; Self::LENGTH];
        bytes[..4].copy_from_slice(&Self::VERSION.to_be_bytes());
        bytes[4..36].copy_from_slice(&self.network_id);
        bytes[36..68].copy_from_slice(&self.quorum_set_hash);
        bytes[68..100].copy_from_slice(&self.checkpoint_id);
        bytes[100..104].copy_from_slice(&self.start_ledger.to_be_bytes());
        bytes[104..].copy_from_slice(&self.end_ledger.to_be_bytes());
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, JournalError> {
        let bytes: &[u8; Self::LENGTH] = bytes.try_into().map_err(|_| JournalError::Length)?;
        if u32::from_be_bytes(field(bytes, 0)) != Self::VERSION {
            return Err(JournalError::Version);
        }
        Ok(Self {
            network_id: field(bytes, 4),
            quorum_set_hash: field(bytes, 36),
            checkpoint_id: field(bytes, 68),
            start_ledger: u32::from_be_bytes(field(bytes, 100)),
            end_ledger: u32::from_be_bytes(field(bytes, 104)),
        })
    }
}

/// The `N` bytes that start at `at`.
fn field<const N: usize>(bytes: &[u8; Journal::LENGTH], at: usize) -> [u8; N] {
    let mut field = [0; N];
    field.copy_from_slice(&bytes[at..at + N]);
    field
}
