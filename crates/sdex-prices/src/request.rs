//! The guest's input.

use price_journal::AssetId;
use stellar_xdr::{AccountId, AlphaNum12, AlphaNum4, Asset, AssetCode, PublicKey, Uint256};

use crate::Error;

/// Which price to work out, and from what.
///
/// Encoded as the 48 bytes of `base`, the 48 bytes of `quote`, and then the evidence:
/// the input of the Stellar guest, unchanged ([`stellar_auth::Evidence`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request<'a> {
    /// The asset that is priced.
    pub base: AssetId,
    /// The asset it is priced in.
    pub quote: AssetId,
    pub evidence: &'a [u8],
}

impl<'a> Request<'a> {
    pub fn decode(input: &'a [u8]) -> Result<Self, Error> {
        let (base, rest) = input.split_first_chunk().ok_or(Error::Truncated)?;
        let (quote, evidence) = rest.split_first_chunk().ok_or(Error::Truncated)?;
        if !names_an_asset(base) || !names_an_asset(quote) {
            return Err(Error::NotAnAsset);
        }
        if base == quote {
            return Err(Error::SameAsset);
        }
        Ok(Self {
            base: *base,
            quote: *quote,
            evidence,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        [&self.base[..], &self.quote, self.evidence].concat()
    }
}

/// The asset with this name: "native", or a code and an issuer such as "USDC:GA5Z...".
pub fn asset(name: &str) -> Result<AssetId, Error> {
    if name == "native" {
        return Ok(asset_id(&Asset::Native));
    }
    let (code, issuer) = name.split_once(':').ok_or(Error::NotAnAsset)?;
    let issuer: AccountId = issuer.parse().map_err(|_| Error::NotAnAsset)?;
    let asset = match code.parse().map_err(|_| Error::NotAnAsset)? {
        AssetCode::CreditAlphanum4(asset_code) => {
            Asset::CreditAlphanum4(AlphaNum4 { asset_code, issuer })
        }
        AssetCode::CreditAlphanum12(asset_code) => {
            Asset::CreditAlphanum12(AlphaNum12 { asset_code, issuer })
        }
    };
    let id = asset_id(&asset);
    names_an_asset(&id).then_some(id).ok_or(Error::NotAnAsset)
}

/// The one [`AssetId`] of an asset.
pub fn asset_id(asset: &Asset) -> AssetId {
    let mut id = [0; 48];
    let (code, issuer): (&[u8], _) = match asset {
        Asset::Native => return id,
        Asset::CreditAlphanum4(asset) => (&asset.asset_code.0, &asset.issuer),
        Asset::CreditAlphanum12(asset) => (&asset.asset_code.0, &asset.issuer),
    };
    let AccountId(PublicKey::PublicKeyTypeEd25519(Uint256(key))) = issuer;
    id[..4].copy_from_slice(&(asset.discriminant() as i32).to_be_bytes());
    id[4..4 + code.len()].copy_from_slice(code);
    id[16..].copy_from_slice(key);
    id
}

/// Whether Stellar could have this asset (`isAssetValid` in stellar-core), so that a
/// journal never names one in two ways.
fn names_an_asset(id: &AssetId) -> bool {
    let lengths = match id[..4] {
        [0, 0, 0, 0] => return id[4..].iter().all(|byte| *byte == 0),
        [0, 0, 0, 1] => 1..=4,
        [0, 0, 0, 2] => 5..=12,
        _ => return false,
    };
    let code = &id[4..16];
    let length = code
        .iter()
        .rposition(|byte| *byte != 0)
        .map_or(0, |at| at + 1);
    lengths.contains(&length) && code[..length].iter().all(u8::is_ascii_alphanumeric)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellar_xdr::{AssetCode12, AssetCode4};

    const XLM: AssetId = [0; 48];

    fn issuer(number: u8) -> AccountId {
        AccountId(PublicKey::PublicKeyTypeEd25519(Uint256([number; 32])))
    }

    /// The 48 bytes of an asset, from its three parts.
    fn id(kind: u8, code: &[u8], issuer: u8) -> AssetId {
        let mut id = [0; 48];
        id[3] = kind;
        id[4..4 + code.len()].copy_from_slice(code);
        id[16..].fill(issuer);
        id
    }

    #[test]
    fn names_an_asset_by_type_code_and_issuer() {
        let short = Asset::CreditAlphanum4(AlphaNum4 {
            asset_code: AssetCode4(*b"USDC"),
            issuer: issuer(7),
        });
        let long = Asset::CreditAlphanum12(AlphaNum12 {
            asset_code: AssetCode12(*b"yUSDC\0\0\0\0\0\0\0"),
            issuer: issuer(8),
        });
        assert_eq!(asset_id(&Asset::Native), XLM);
        assert_eq!(asset_id(&short), id(1, b"USDC", 7));
        assert_eq!(asset_id(&long), id(2, b"yUSDC", 8));
    }

    #[test]
    fn reads_the_name_of_an_asset() {
        let key = issuer(7).to_string();
        assert_eq!(asset("native"), Ok(XLM));
        assert_eq!(asset(&format!("USDC:{key}")), Ok(id(1, b"USDC", 7)));
        assert_eq!(asset(&format!("yUSDC:{key}")), Ok(id(2, b"yUSDC", 7)));
        let last_letter_gone = &key[..key.len() - 1];
        let wrong = [
            "XLM".to_owned(),
            "USDC".to_owned(),
            format!(":{key}"),
            format!("US-C:{key}"),
            format!("THIRTEENCHARS:{key}"),
            format!("USDC:{last_letter_gone}"),
        ];
        for name in wrong {
            assert_eq!(asset(&name), Err(Error::NotAnAsset), "{name}");
        }
    }

    #[test]
    fn accepts_every_code_that_stellar_allows() {
        let key = issuer(7).to_string();
        let codes = [
            (1, "A"),
            (1, "usd"),
            (1, "z9Z0"),
            (2, "abcde"),
            (2, "Twelve12code"),
        ];
        for (kind, code) in codes {
            let expected = id(kind, code.as_bytes(), 7);
            assert_eq!(asset(&format!("{code}:{key}")), Ok(expected), "{code}");
            let input = [expected, XLM].concat();
            assert!(Request::decode(&input).is_ok(), "{code}");
        }
    }

    #[test]
    fn has_the_documented_encoding() {
        let request = Request {
            base: XLM,
            quote: id(1, b"USDC", 7),
            evidence: b"evidence",
        };
        let expected = [&XLM[..], &id(1, b"USDC", 7), b"evidence"].concat();
        assert_eq!(request.encode(), expected);
        assert_eq!(Request::decode(&expected), Ok(request));
    }

    #[test]
    fn refuses_an_input_that_ends_inside_the_assets() {
        let input = [XLM, id(1, b"USDC", 7)].concat();
        for length in 0..input.len() {
            assert_eq!(Request::decode(&input[..length]), Err(Error::Truncated));
        }
    }

    #[test]
    fn refuses_bytes_that_name_no_asset() {
        let mut other_type = id(1, b"USDC", 7);
        other_type[0] = 1;
        let wrong = [
            ("XLM with a code", id(0, b"XLM", 0)),
            ("XLM with an issuer", id(0, b"", 7)),
            ("no such type", id(3, b"USDC", 7)),
            ("type 16777217", other_type),
            ("no code", id(1, b"", 7)),
            ("a short code as a long one", id(2, b"USDC", 7)),
            ("a long code as a short one", id(1, b"yUSDC", 7)),
            ("a gap in the code", id(1, b"US\0C", 7)),
            ("a sign in the code", id(1, b"US-C", 7)),
        ];
        for (what, asset) in wrong {
            for (base, quote) in [(asset, XLM), (XLM, asset)] {
                let input = [base, quote].concat();
                assert_eq!(Request::decode(&input), Err(Error::NotAnAsset), "{what}");
            }
        }
    }

    #[test]
    fn refuses_a_pair_of_one_asset() {
        for asset in [XLM, id(1, b"USDC", 7)] {
            let input = [asset, asset].concat();
            assert_eq!(Request::decode(&input), Err(Error::SameAsset));
        }
        // Two issuers make two assets, whatever they call them.
        let input = [id(1, b"USDC", 7), id(1, b"USDC", 8)].concat();
        assert!(Request::decode(&input).is_ok());
    }
}
