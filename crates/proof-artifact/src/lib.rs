//! The proof files, and the checks they must pass. Nothing here can make a proof.

use std::fmt;

use price_journal::PriceJournal;
use risc0_zkvm::{
    sha::{Digestible, Impl, Sha256},
    Groth16Receipt, Groth16ReceiptVerifierParameters, InnerReceipt, MaybePruned, Receipt,
    ReceiptClaim,
};
use serde::{Deserialize, Serialize};

mod stark;

pub use stark::Stark;

/// The version of the file formats.
pub const SCHEMA_VERSION: u32 = 1;
/// The only RISC Zero release whose proofs are accepted.
pub const RISC0_VERSION: &str = "3.2.0";
/// The first four bytes of that release's Groth16 verifier parameters.
/// Release 3.1.0 has 0xe71e6620, and its verifier accepts forged proofs.
pub const SELECTOR: [u8; 4] = [0x2f, 0x34, 0xb7, 0x62];
/// The selector, then the 256-byte Groth16 proof.
pub const SEAL_LENGTH: usize = 260;
/// The size of BN254's base field. The proof is eight numbers below it.
const FIELD_SIZE: [u8; 32] = [
    0x30, 0x64, 0x4e, 0x72, 0xe1, 0x31, 0xa0, 0x29, 0xb8, 0x50, 0x45, 0xb6, 0x81, 0x81, 0x58, 0x5d,
    0x97, 0x81, 0x6a, 0x91, 0x68, 0x71, 0xca, 0x8d, 0x3c, 0x20, 0x8c, 0x16, 0xd8, 0x7c, 0xfd, 0x47,
];

/// One Groth16 proof, with everything needed to check it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub schema_version: u32,
    /// Which guest ran.
    #[serde(with = "hex::serde")]
    pub image_id: [u8; 32],
    /// What a contract receives: the selector, then the Groth16 proof.
    #[serde(with = "hex::serde")]
    pub seal: Vec<u8>,
    #[serde(with = "hex::serde")]
    pub selector: [u8; 4],
    /// What the guest published.
    #[serde(with = "hex::serde")]
    pub journal: Vec<u8>,
    /// SHA-256 of the journal.
    #[serde(with = "hex::serde")]
    pub journal_digest: [u8; 32],
    /// SHA-256 of the guest binary. The proof does not cover it: rebuild the guest to check it.
    #[serde(with = "hex::serde")]
    pub guest_build_hash: [u8; 32],
    pub risc0_version: String,
    /// Digest of the Groth16 verifying key, which is the public result of the trusted setup.
    #[serde(with = "hex::serde")]
    pub trusted_setup_id: [u8; 32],
    /// The ID of the Stellar network the journal is about, in hex. Empty if the journal names
    /// none. It is here to be read: the journal is what the proof covers.
    pub network_id: Option<String>,
    /// SHA-256 of the input the guest read. The proof does not cover it.
    #[serde(with = "hex::serde")]
    pub input_manifest_hash: [u8; 32],
    pub proving_metadata: ProvingMetadata,
}

/// The prover's own notes. Nothing proves them.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProvingMetadata {
    /// Unix time, in seconds.
    pub finished_at: u64,
    pub seconds: u64,
    pub segments: u64,
    pub total_cycles: u64,
    pub user_cycles: u64,
    /// A run is proved in pieces of at most this many cycles, as a power of two.
    pub segment_limit_po2: u32,
    /// The GPUs the prover could use. Empty for a proof made on the CPU.
    pub gpus: Vec<String>,
    /// The most memory in use on any one GPU while proving.
    pub peak_gpu_memory_mib: Option<u64>,
    pub cpu: String,
    pub cpu_threads: u64,
    pub memory_mib: u64,
    /// The most memory in use on the whole machine while proving.
    pub peak_memory_mib: u64,
    /// How many of the seconds went into the last step, from the STARK proof to the Groth16
    /// one. Empty if it was not measured on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap_seconds: Option<u64>,
}

/// Why a proof was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    NotGroth16,
    NotStark,
    Malformed,
    SchemaVersion,
    Risc0Version,
    SealLength,
    Selector,
    TrustedSetup,
    NetworkClaim,
    JournalDigest,
    ImageId,
    Proof,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotGroth16 => "the receipt is not a Groth16 one",
            Self::NotStark => "the receipt is not a STARK proof",
            Self::Malformed => "the bytes are not a receipt",
            Self::SchemaVersion => "unknown version of the file format",
            Self::Risc0Version => "made for another RISC Zero release",
            Self::SealLength => "the seal has the wrong length",
            Self::Selector => "the seal is for another verifier",
            Self::TrustedSetup => "made with another trusted setup",
            Self::NetworkClaim => "names another Stellar network than its journal does",
            Self::JournalDigest => "the journal digest is not that of the journal",
            Self::ImageId => "a proof of another program",
            Self::Proof => "the proof does not hold for this program and journal",
        })
    }
}

impl std::error::Error for Rejection {}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    (*Impl::hash_bytes(bytes)).into()
}

/// Refuses with `reason` unless `holds`.
fn require(holds: bool, reason: Rejection) -> Result<(), Rejection> {
    holds.then_some(()).ok_or(reason)
}

/// The network a journal is about. Only the price guest's journal names one: the one of
/// Milestone 1's guest is a bare hash.
fn network_of(journal: &[u8]) -> Option<String> {
    let journal = PriceJournal::decode(journal).ok()?;
    Some(hex::encode(journal.network_id))
}

impl Artifact {
    /// Fills in the file for a finished receipt. It does not check the proof: call [`verify`]
    /// on the result.
    ///
    /// [`verify`]: Self::verify
    pub fn from_receipt(
        receipt: &Receipt,
        image_id: [u8; 32],
        input: &[u8],
        guest_binary: &[u8],
        proving_metadata: ProvingMetadata,
    ) -> Result<Self, Rejection> {
        let InnerReceipt::Groth16(groth16) = &receipt.inner else {
            return Err(Rejection::NotGroth16);
        };
        let mut selector = [0; 4];
        selector.copy_from_slice(&groth16.verifier_parameters.as_bytes()[..4]);
        let setup = Groth16ReceiptVerifierParameters::default().verifying_key;
        Ok(Self {
            schema_version: SCHEMA_VERSION,
            image_id,
            seal: [&selector[..], &groth16.seal].concat(),
            selector,
            journal: receipt.journal.bytes.clone(),
            journal_digest: sha256(&receipt.journal.bytes),
            guest_build_hash: sha256(guest_binary),
            risc0_version: RISC0_VERSION.into(),
            trusted_setup_id: setup.digest().into(),
            network_id: network_of(&receipt.journal.bytes),
            input_manifest_hash: sha256(input),
            proving_metadata,
        })
    }

    /// Checks that the guest `image_id` ran to its end and published this journal.
    ///
    /// The verifier settings are the ones built into this crate, never the file's. The caller
    /// says which guest it expects, because a proof of some other program is valid too.
    pub fn verify(&self, image_id: [u8; 32]) -> Result<(), Rejection> {
        let parameters = Groth16ReceiptVerifierParameters::default();
        let setup: [u8; 32] = parameters.verifying_key.digest().into();

        require(
            self.schema_version == SCHEMA_VERSION,
            Rejection::SchemaVersion,
        )?;
        require(self.risc0_version == RISC0_VERSION, Rejection::Risc0Version)?;
        require(self.seal.len() == SEAL_LENGTH, Rejection::SealLength)?;
        let (selector, proof) = self.seal.split_at(SELECTOR.len());
        require(
            selector == SELECTOR && self.selector == SELECTOR,
            Rejection::Selector,
        )?;
        require(self.trusted_setup_id == setup, Rejection::TrustedSetup)?;
        require(
            self.network_id == network_of(&self.journal),
            Rejection::NetworkClaim,
        )?;
        require(
            self.journal_digest == sha256(&self.journal),
            Rejection::JournalDigest,
        )?;
        require(self.image_id == image_id, Rejection::ImageId)?;
        // RISC Zero ignores the highest bits of some of these numbers, so it takes several
        // spellings of one proof. Here only the plain one counts.
        let plain = proof.chunks(32).all(|number| *number < FIELD_SIZE[..]);
        require(plain, Rejection::Proof)?;

        let claim = MaybePruned::Value(ReceiptClaim::ok(image_id, self.journal.clone()));
        let groth16 = Groth16Receipt::new(proof.to_vec(), claim, parameters.digest());
        Receipt::new(InnerReceipt::Groth16(groth16), self.journal.clone())
            .verify(image_id)
            .map_err(|_| Rejection::Proof)
    }
}
