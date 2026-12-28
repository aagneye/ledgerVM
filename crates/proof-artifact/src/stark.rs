//! The proof as it is before the last step, which turns it into a Groth16 proof.

use risc0_zkvm::{InnerReceipt, Receipt};
use serde::{Deserialize, Serialize};

use crate::{require, sha256, ProvingMetadata, Rejection, RISC0_VERSION, SCHEMA_VERSION};

/// The first byte of a succinct receipt: the place of its kind in [`InnerReceipt`].
const SUCCINCT: u8 = 1;

/// A STARK proof, with everything needed to check it.
///
/// It is about 800 times as large as the Groth16 proof, and no contract can check it. It is
/// kept for two reasons. The last step can be repeated from it without proving everything
/// again. And it needs neither a trusted setup nor the BN254 curve, so it still means
/// something if those fail.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stark {
    pub schema_version: u32,
    /// Which guest ran.
    #[serde(with = "hex::serde")]
    pub image_id: [u8; 32],
    /// RISC Zero's succinct receipt, which holds the journal too, in its Borsh encoding.
    #[serde(with = "hex::serde")]
    pub receipt: Vec<u8>,
    /// SHA-256 of the guest binary. The proof does not cover it: rebuild the guest to check it.
    #[serde(with = "hex::serde")]
    pub guest_build_hash: [u8; 32],
    pub risc0_version: String,
    /// SHA-256 of the input the guest read. The proof does not cover it.
    #[serde(with = "hex::serde")]
    pub input_manifest_hash: [u8; 32],
    pub proving_metadata: ProvingMetadata,
}

impl Stark {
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
        require(is_stark(receipt), Rejection::NotStark)?;
        Ok(Self {
            schema_version: SCHEMA_VERSION,
            image_id,
            receipt: borsh::to_vec(receipt).map_err(|_| Rejection::Malformed)?,
            guest_build_hash: sha256(guest_binary),
            risc0_version: RISC0_VERSION.into(),
            input_manifest_hash: sha256(input),
            proving_metadata,
        })
    }

    /// Checks that the guest `image_id` ran to its end, and returns the receipt with what it
    /// published. The verifier settings are the ones built into RISC Zero, never the file's.
    pub fn verify(&self, image_id: [u8; 32]) -> Result<Receipt, Rejection> {
        require(
            self.schema_version == SCHEMA_VERSION,
            Rejection::SchemaVersion,
        )?;
        require(self.risc0_version == RISC0_VERSION, Rejection::Risc0Version)?;
        require(self.image_id == image_id, Rejection::ImageId)?;
        // Before reading the rest: a composite receipt can hold others, without a limit, and
        // reading enough of them would overflow the stack.
        require(self.receipt.first() == Some(&SUCCINCT), Rejection::NotStark)?;
        let receipt: Receipt =
            borsh::from_slice(&self.receipt).map_err(|_| Rejection::Malformed)?;
        // RISC Zero would accept every kind of receipt here.
        require(is_stark(&receipt), Rejection::NotStark)?;
        receipt.verify(image_id).map_err(|_| Rejection::Proof)?;
        Ok(receipt)
    }
}

fn is_stark(receipt: &Receipt) -> bool {
    matches!(receipt.inner, InnerReceipt::Succinct(_))
}
