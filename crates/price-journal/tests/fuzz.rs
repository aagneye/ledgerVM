//! Gives the journal reader random and changed bytes. The guest writes with this code and the
//! contract reads with it, so what holds here holds for both. The properties:
//!
//! 1. It never panics, whatever the bytes are.
//! 2. One meaning per byte string, and one byte string per meaning: whatever it accepts,
//!    writing it again gives the same bytes.
//! 3. A changed journal is refused, or says something else than the original. It never passes
//!    for the original.
//!
//! `LEDGERVM_FUZZ_ROUNDS` sets how long it runs, and `LEDGERVM_FUZZ_SEED` where it starts.

use price_journal::{JournalError, PriceJournal};

mod random;
use random::{rounds, Random};

const ROUNDS: u64 = 100_000;

/// Often all zeros or all ones, where mistakes hide.
fn bytes<const N: usize>(random: &mut Random) -> [u8; N] {
    match random.below(8) {
        0 => [0; N],
        1 => [0xff; N],
        _ => std::array::from_fn(|_| random.next() as u8),
    }
}

fn journal(random: &mut Random) -> PriceJournal {
    PriceJournal {
        network_id: bytes(random),
        quorum_set_hash: bytes(random),
        checkpoint_id: bytes(random),
        start_ledger: u32::from_be_bytes(bytes(random)),
        end_ledger: u32::from_be_bytes(bytes(random)),
        base: bytes(random),
        quote: bytes(random),
        twap_start_ms: u64::from_be_bytes(bytes(random)),
        twap_end_ms: u64::from_be_bytes(bytes(random)),
        trade_count: u32::from_be_bytes(bytes(random)),
        base_volume: u128::from_be_bytes(bytes(random)),
        quote_volume: u128::from_be_bytes(bytes(random)),
        twap: u128::from_be_bytes(bytes(random)),
        vwap: u128::from_be_bytes(bytes(random)),
    }
}

/// Properties 1 and 2, for any bytes.
fn read(bytes: &[u8]) -> Result<PriceJournal, JournalError> {
    let journal = PriceJournal::decode(bytes)?;
    assert_eq!(
        journal.encode()[..],
        *bytes,
        "two byte strings, one meaning"
    );
    Ok(journal)
}

#[test]
fn every_journal_survives_being_written_and_read() {
    let mut random = Random::from_env();
    for _ in 0..rounds(ROUNDS) {
        let journal = journal(&mut random);
        assert_eq!(read(&journal.encode()), Ok(journal));
    }
}

#[test]
fn a_changed_journal_never_passes_for_the_original() {
    let mut random = Random::from_env();
    for round in 0..rounds(ROUNDS) {
        let original = journal(&mut random);
        let mut bytes = original.encode().to_vec();
        for _ in 0..=random.below(4) {
            let at = random.below(bytes.len().max(1));
            match random.below(4) {
                0 if at < bytes.len() => bytes[at] ^= 1 << random.below(8),
                1 if at < bytes.len() => bytes[at] = random.next() as u8,
                2 => bytes.truncate(at),
                _ => bytes.push(random.next() as u8),
            }
        }
        let unchanged = bytes == original.encode();
        let same = read(&bytes) == Ok(original);
        assert_eq!(same, unchanged, "round {round}: {bytes:02x?}");
    }
}

#[test]
fn random_bytes_are_refused_or_read_exactly() {
    let mut random = Random::from_env();
    for _ in 0..rounds(ROUNDS) {
        let length = match random.below(3) {
            0 => PriceJournal::LENGTH,
            _ => random.below(2 * PriceJournal::LENGTH),
        };
        let mut bytes: Vec<u8> = (0..length).map(|_| random.next() as u8).collect();
        // Half of them get past the two constants.
        if random.below(2) == 0 && length == PriceJournal::LENGTH {
            bytes[..4].copy_from_slice(&PriceJournal::VERSION.to_be_bytes());
            bytes[288..].copy_from_slice(&PriceJournal::DECIMALS.to_be_bytes());
            assert!(read(&bytes).is_ok());
        }
        let accepted = read(&bytes).is_ok();
        assert!(!accepted || length == PriceJournal::LENGTH);
    }
}
