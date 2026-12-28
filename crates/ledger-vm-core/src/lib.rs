//! What the guest and the host must agree on byte for byte.
#![no_std]

#[cfg(test)]
extern crate std;

mod journal;

pub use journal::{Journal, JournalError};

/// Largest payload the guest accepts, in bytes.
pub const MAX_PAYLOAD: usize = 1 << 20;

/// Hashed in front of the payload, so the journal cannot be mistaken for another hash.
pub const ECHO_DOMAIN: &[u8] = b"ledgervm/m1/echo/v1";

/// Why an input was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputError {
    /// Fewer than the four length bytes.
    MissingLength,
    /// The declared length is over [`MAX_PAYLOAD`].
    TooLarge,
    /// The bytes after the length are fewer or more than it declares.
    LengthMismatch,
}

/// Reads the canonical input: a 4-byte big-endian length, then exactly that many bytes.
pub fn parse_input(input: &[u8]) -> Result<&[u8], InputError> {
    let (length, payload) = input
        .split_first_chunk::<4>()
        .ok_or(InputError::MissingLength)?;
    let declared = u32::from_be_bytes(*length) as usize;
    if declared > MAX_PAYLOAD {
        return Err(InputError::TooLarge);
    }
    if payload.len() != declared {
        return Err(InputError::LengthMismatch);
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;

    #[test]
    fn returns_the_payload_of_a_canonical_input() {
        assert_eq!(
            parse_input(&[0, 0, 0, 3, b'a', b'b', b'c']),
            Ok(&b"abc"[..])
        );
        assert_eq!(parse_input(&[0, 0, 0, 0]), Ok(&b""[..]));
    }

    #[test]
    fn rejects_an_input_without_all_four_length_bytes() {
        assert_eq!(parse_input(&[]), Err(InputError::MissingLength));
        assert_eq!(parse_input(&[0, 0, 0]), Err(InputError::MissingLength));
    }

    #[test]
    fn rejects_trailing_bytes() {
        assert_eq!(
            parse_input(&[0, 0, 0, 1, b'a', b'b']),
            Err(InputError::LengthMismatch)
        );
    }

    #[test]
    fn rejects_fewer_bytes_than_declared() {
        assert_eq!(
            parse_input(&[0, 0, 0, 2, b'a']),
            Err(InputError::LengthMismatch)
        );
    }

    #[test]
    fn accepts_the_limit_and_rejects_one_byte_over() {
        let mut input = vec![0u8; 4 + MAX_PAYLOAD];
        input[..4].copy_from_slice(&(MAX_PAYLOAD as u32).to_be_bytes());
        assert_eq!(parse_input(&input).map(<[u8]>::len), Ok(MAX_PAYLOAD));

        let declared = (MAX_PAYLOAD as u32 + 1).to_be_bytes();
        assert_eq!(parse_input(&declared), Err(InputError::TooLarge));
    }
}
