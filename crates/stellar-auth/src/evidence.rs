//! The guest's input.

use std::borrow::Cow;

use crate::Error;

/// What the guest needs to check a range of ledgers. All of it comes from the host, so
/// none of it is true until it is checked.
///
/// Encoded in this order, with nothing in between or after:
///
/// | Field | Encoding |
/// |---|---|
/// | `network_id` | 32 bytes |
/// | `quorum_set` | bytes |
/// | `tx_set` | bytes |
/// | `envelopes` | a count, then bytes for each |
/// | `ledgers` | a count, then for each the bytes of its header and of its results |
///
/// "Bytes" are a length and then that many bytes. Counts and lengths are 4-byte
/// big-endian numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence<'a> {
    /// SHA-256 of the network's passphrase.
    pub network_id: [u8; 32],
    /// XDR `SCPQuorumSet`: the validators to rely on, and how many of them.
    pub quorum_set: Cow<'a, [u8]>,
    /// XDR `GeneralizedTransactionSet` of the ledger after the last one.
    pub tx_set: Cow<'a, [u8]>,
    /// XDR `SCPEnvelope`s: what validators signed about that ledger.
    pub envelopes: Vec<Cow<'a, [u8]>>,
    /// The ledgers in question, oldest first.
    pub ledgers: Vec<Ledger<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger<'a> {
    /// XDR `LedgerHeader`.
    pub header: Cow<'a, [u8]>,
    /// XDR `TransactionResultSet`.
    pub results: Cow<'a, [u8]>,
}

impl<'a> Evidence<'a> {
    pub fn decode(input: &'a [u8]) -> Result<Self, Error> {
        let mut input = Reader(input);
        let evidence = Self {
            network_id: input.array()?,
            quorum_set: input.bytes()?,
            tx_set: input.bytes()?,
            envelopes: input.list(Reader::bytes)?,
            ledgers: input.list(|input| {
                Ok(Ledger {
                    header: input.bytes()?,
                    results: input.bytes()?,
                })
            })?,
        };
        if !input.0.is_empty() {
            return Err(Error::TrailingBytes);
        }
        Ok(evidence)
    }

    /// Panics if a part is longer than 4 GiB. The guest never encodes.
    pub fn encode(&self) -> Vec<u8> {
        fn number(output: &mut Vec<u8>, number: usize) {
            let number = u32::try_from(number).expect("over 4 GiB");
            output.extend(number.to_be_bytes());
        }
        fn bytes(output: &mut Vec<u8>, bytes: &[u8]) {
            number(output, bytes.len());
            output.extend(bytes);
        }
        let mut output = self.network_id.to_vec();
        bytes(&mut output, &self.quorum_set);
        bytes(&mut output, &self.tx_set);
        number(&mut output, self.envelopes.len());
        for envelope in &self.envelopes {
            bytes(&mut output, envelope);
        }
        number(&mut output, self.ledgers.len());
        for ledger in &self.ledgers {
            bytes(&mut output, &ledger.header);
            bytes(&mut output, &ledger.results);
        }
        output
    }
}

/// The part of the input that is not read yet.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let (array, rest) = self.0.split_first_chunk().ok_or(Error::Truncated)?;
        self.0 = rest;
        Ok(*array)
    }

    fn number(&mut self) -> Result<u32, Error> {
        self.array().map(u32::from_be_bytes)
    }

    fn bytes(&mut self) -> Result<Cow<'a, [u8]>, Error> {
        let length = self.number()? as usize;
        let (bytes, rest) = self.0.split_at_checked(length).ok_or(Error::Truncated)?;
        self.0 = rest;
        Ok(bytes.into())
    }

    fn list<T>(&mut self, item: impl Fn(&mut Self) -> Result<T, Error>) -> Result<Vec<T>, Error> {
        (0..self.number()?).map(|_| item(self)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence() -> Evidence<'static> {
        Evidence {
            network_id: [7; 32],
            quorum_set: b"quorum".into(),
            tx_set: b"".into(),
            envelopes: vec![b"one".into(), b"two".into()],
            ledgers: vec![Ledger {
                header: b"header".into(),
                results: b"results".into(),
            }],
        }
    }

    #[test]
    fn has_the_documented_encoding() {
        let expected = [
            &[7; 32][..],
            b"\0\0\0\x06quorum",
            b"\0\0\0\0",
            b"\0\0\0\x02\0\0\0\x03one\0\0\0\x03two",
            b"\0\0\0\x01\0\0\0\x06header\0\0\0\x07results",
        ];
        assert_eq!(evidence().encode(), expected.concat());
    }

    #[test]
    fn decodes_what_it_encodes() {
        assert_eq!(Evidence::decode(&evidence().encode()), Ok(evidence()));
    }

    #[test]
    fn refuses_an_input_cut_short_anywhere() {
        let input = evidence().encode();
        for length in 0..input.len() {
            assert_eq!(Evidence::decode(&input[..length]), Err(Error::Truncated));
        }
    }

    #[test]
    fn refuses_trailing_bytes() {
        let mut input = evidence().encode();
        input.push(0);
        assert_eq!(Evidence::decode(&input), Err(Error::TrailingBytes));
    }

    #[test]
    fn refuses_a_count_or_a_length_far_beyond_the_input() {
        let input = evidence().encode();
        for at in [32, 42, 46, 50, 64, 68] {
            let mut input = input.clone();
            input[at..at + 4].copy_from_slice(&[0xff; 4]);
            assert_eq!(Evidence::decode(&input), Err(Error::Truncated), "at {at}");
        }
    }
}
