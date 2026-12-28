//! Ledger headers, and the transaction results they commit to.

use stellar_xdr::LedgerHeader;

use crate::{read, sha256, Error, Ledger};

/// The protocol version whose ledgers are accepted. A later one may change what a
/// header or a signature means, so it needs a new look, and a new guest.
pub const PROTOCOL: u32 = 30;

/// Ledgers that follow each other. That alone does not make them Stellar's: anyone can
/// write such a chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chain {
    pub first: u32,
    pub last: u32,
    /// SHA-256 of the last header, which is that ledger's hash.
    pub last_hash: [u8; 32],
}

/// Checks that each header names the one before it as its parent, and that each set of
/// results is the one its header commits to.
pub fn check_chain(ledgers: &[Ledger]) -> Result<Chain, Error> {
    let mut chain: Option<Chain> = None;
    for ledger in ledgers {
        let header: LedgerHeader = read(&ledger.header, "ledger header")?;
        let number = header.ledger_seq;
        if header.ledger_version != PROTOCOL {
            return Err(Error::UnsupportedProtocol(header.ledger_version));
        }
        if let Some(before) = chain {
            if header.previous_ledger_hash.0 != before.last_hash {
                return Err(Error::BrokenChain(number));
            }
            if before.last.checked_add(1) != Some(number) {
                return Err(Error::WrongSequence(number));
            }
        }
        if header.tx_set_result_hash.0 != sha256(&ledger.results) {
            return Err(Error::WrongResults(number));
        }
        chain = Some(Chain {
            first: chain.map_or(number, |chain| chain.first),
            last: number,
            last_hash: sha256(&ledger.header),
        });
    }
    chain.ok_or(Error::NoLedgers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellar_xdr::{Hash, Limits, WriteXdr};

    /// The XDR of a transaction result set without transactions.
    const NO_RESULTS: &[u8] = &[0, 0, 0, 0];

    fn encode(header: &LedgerHeader) -> Vec<u8> {
        header.to_xdr(Limits::none()).unwrap()
    }

    /// Made-up headers of ledgers 7, 8 and 9, each naming the one before it.
    fn headers() -> [Vec<u8>; 3] {
        let mut parent = Hash([1; 32]);
        [7, 8, 9].map(|ledger_seq| {
            let header = encode(&LedgerHeader {
                ledger_version: PROTOCOL,
                previous_ledger_hash: parent.clone(),
                tx_set_result_hash: Hash(sha256(NO_RESULTS)),
                ledger_seq,
                ..Default::default()
            });
            parent = Hash(sha256(&header));
            header
        })
    }

    fn ledgers(headers: &[Vec<u8>]) -> Vec<Ledger<'_>> {
        let ledger = |header: &'_ Vec<u8>| Ledger {
            header: header.clone().into(),
            results: NO_RESULTS.into(),
        };
        headers.iter().map(ledger).collect()
    }

    /// Changes one of the headers, and then checks the chain.
    fn with(index: usize, change: impl FnOnce(&mut LedgerHeader)) -> Result<Chain, Error> {
        let mut headers = headers();
        let mut header = crate::read(&headers[index], "header").unwrap();
        change(&mut header);
        headers[index] = encode(&header);
        check_chain(&ledgers(&headers))
    }

    #[test]
    fn accepts_ledgers_that_follow_each_other() {
        let headers = headers();
        let expected = Chain {
            first: 7,
            last: 9,
            last_hash: sha256(&headers[2]),
        };
        assert_eq!(check_chain(&ledgers(&headers)), Ok(expected));
    }

    #[test]
    fn accepts_a_single_ledger() {
        let headers = headers();
        let chain = check_chain(&ledgers(&headers[..1])).unwrap();
        assert_eq!((chain.first, chain.last), (7, 7));
        assert_eq!(chain.last_hash, sha256(&headers[0]));
    }

    #[test]
    fn refuses_an_empty_range() {
        assert_eq!(check_chain(&[]), Err(Error::NoLedgers));
    }

    #[test]
    fn refuses_a_changed_ledger_in_the_middle() {
        // Ledger 9 still names the ledger 8 it was built on.
        let change = with(1, |header| header.total_coins += 1);
        assert_eq!(change, Err(Error::BrokenChain(9)));
    }

    #[test]
    fn refuses_another_parent() {
        let change = with(1, |header| header.previous_ledger_hash = Hash([2; 32]));
        assert_eq!(change, Err(Error::BrokenChain(8)));
    }

    #[test]
    fn refuses_ledgers_out_of_order_or_missing() {
        let [first, second, third] = headers();
        let missing = [first.clone(), third];
        assert_eq!(
            check_chain(&ledgers(&missing)),
            Err(Error::BrokenChain(9)),
            "one is missing"
        );
        assert_eq!(
            check_chain(&ledgers(&[second, first])),
            Err(Error::BrokenChain(7)),
            "in reverse"
        );
    }

    #[test]
    fn refuses_a_number_that_is_not_the_next_one() {
        assert_eq!(
            with(2, |header| header.ledger_seq = 10),
            Err(Error::WrongSequence(10))
        );
        assert_eq!(
            with(2, |header| header.ledger_seq = 8),
            Err(Error::WrongSequence(8))
        );
    }

    #[test]
    fn refuses_a_number_after_the_largest_one() {
        // Ledger 4294967295 has no next one. Adding one must not start again at 0.
        let mut headers = headers();
        let mut last: LedgerHeader = crate::read(&headers[0], "header").unwrap();
        last.ledger_seq = u32::MAX;
        headers[0] = encode(&last);
        let mut next: LedgerHeader = crate::read(&headers[1], "header").unwrap();
        next.ledger_seq = 0;
        next.previous_ledger_hash = Hash(sha256(&headers[0]));
        headers[1] = encode(&next);
        assert_eq!(
            check_chain(&ledgers(&headers[..2])),
            Err(Error::WrongSequence(0))
        );
    }

    #[test]
    fn refuses_other_results() {
        let headers = headers();
        let mut ledgers = ledgers(&headers);
        ledgers[1].results = vec![0, 0, 0, 1].into();
        assert_eq!(check_chain(&ledgers), Err(Error::WrongResults(8)));
        ledgers[1].results = vec![].into();
        assert_eq!(check_chain(&ledgers), Err(Error::WrongResults(8)));
    }

    #[test]
    fn refuses_another_protocol() {
        for version in [PROTOCOL - 1, PROTOCOL + 1] {
            assert_eq!(
                with(2, |header| header.ledger_version = version),
                Err(Error::UnsupportedProtocol(version))
            );
        }
    }

    #[test]
    fn refuses_a_header_with_bytes_missing_or_left_over() {
        let malformed = Err(Error::Malformed("ledger header"));
        let mut headers = headers();
        headers[2].extend([0; 4]);
        assert_eq!(check_chain(&ledgers(&headers)), malformed);
        let short = headers[2].len() - 8;
        headers[2].truncate(short);
        assert_eq!(check_chain(&ledgers(&headers)), malformed);
    }
}
