//! Both average prices, in whole numbers only.
//!
//! A price is an amount of `quote` divided by an amount of `base`, times 10^14 and
//! rounded down. All trades of a ledger give one price together, their volumes added up:
//! they close at the same moment, so their order says nothing about time.
//!
//! - **VWAP**, weighted by volume: the price of all trades in the range together.
//! - **TWAP**, weighted by time: the price of a ledger holds from its close until the next
//!   ledger with a trade closes, or until the last ledger closes. The TWAP is the average
//!   over that time. It begins at the first ledger with a trade, because no price is known
//!   before it. No time passes after the last ledger, so its trades count for the VWAP only.

use price_journal::PriceJournal;

use crate::{Error, LedgerTrades};

/// The part of the journal that comes from the trades. [`PriceJournal`] describes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Averages {
    pub twap_start_ms: u64,
    pub twap_end_ms: u64,
    pub trade_count: u32,
    pub base_volume: u128,
    pub quote_volume: u128,
    pub twap: u128,
    pub vwap: u128,
}

/// The averages over ledgers that follow each other.
pub(crate) fn averages(ledgers: &[LedgerTrades]) -> Result<Averages, Error> {
    let mut trade_count = 0;
    let mut all = Volume::default();
    let mut price = None;
    // Price times milliseconds, added up, and the milliseconds alone.
    let (mut weighted, mut time) = (0u128, 0u64);
    for (at, ledger) in ledgers.iter().enumerate() {
        if !ledger.trades.is_empty() {
            let mut volume = Volume::default();
            for trade in &ledger.trades {
                volume.base += u128::from(trade.base_amount);
                volume.quote += u128::from(trade.quote_amount);
            }
            price = Some(volume.price()?);
            all.base += volume.base;
            all.quote += volume.quote;
            trade_count += ledger.trades.len();
        }
        let Some(next) = ledgers.get(at + 1) else {
            break;
        };
        if next.close_time_ms <= ledger.close_time_ms {
            return Err(Error::BadCloseTime(next.ledger));
        }
        if let Some(price) = price {
            let held = next.close_time_ms - ledger.close_time_ms;
            weighted = u128::from(held)
                .checked_mul(price)
                .and_then(|more| weighted.checked_add(more))
                .ok_or(Error::Overflow)?;
            time += held;
        }
    }
    let last = match ledgers.last() {
        Some(last) if trade_count > 0 => last,
        _ => return Err(Error::NoTrades),
    };
    if time == 0 {
        return Err(Error::NoTime);
    }
    Ok(Averages {
        twap_start_ms: last.close_time_ms - time,
        twap_end_ms: last.close_time_ms,
        trade_count: trade_count.try_into().map_err(|_| Error::Overflow)?,
        base_volume: all.base,
        quote_volume: all.quote,
        twap: weighted / u128::from(time),
        vwap: all.price()?,
    })
}

/// Amounts of both assets. Adding them up cannot go over: that would take 2^64 trades.
#[derive(Default)]
struct Volume {
    base: u128,
    quote: u128,
}

impl Volume {
    fn price(&self) -> Result<u128, Error> {
        const ONE: u128 = 10u128.pow(PriceJournal::DECIMALS);
        let quote = self.quote.checked_mul(ONE).ok_or(Error::Overflow)?;
        quote.checked_div(self.base).ok_or(Error::NoTrades)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Trade;

    /// The number for a price of 1.
    const ONE: u128 = 100_000_000_000_000;

    /// Ledgers 1, 2, 3 and so on, each with its closing time and the amounts of `base` and
    /// `quote` in its trades.
    fn ledgers(ledgers: &[(u64, &[(u64, u64)])]) -> Vec<LedgerTrades> {
        let trade = |&(base_amount, quote_amount): &(u64, u64)| Trade {
            transaction: 1,
            operation: 1,
            fill: 0,
            base_amount,
            quote_amount,
            base_sold: true,
        };
        (1..)
            .zip(ledgers)
            .map(|(ledger, (close_time_ms, trades))| LedgerTrades {
                ledger,
                close_time_ms: *close_time_ms,
                trades: trades.iter().map(trade).collect(),
            })
            .collect()
    }

    /// The TWAP and the VWAP.
    fn prices(of: &[(u64, &[(u64, u64)])]) -> Result<(u128, u128), Error> {
        averages(&ledgers(of)).map(|averages| (averages.twap, averages.vwap))
    }

    #[test]
    fn gives_the_price_of_a_single_trade() {
        let one = ledgers(&[(5_000, &[(200, 50)]), (10_000, &[])]);
        let expected = Averages {
            twap_start_ms: 5_000,
            twap_end_ms: 10_000,
            trade_count: 1,
            base_volume: 200,
            quote_volume: 50,
            twap: ONE / 4,
            vwap: ONE / 4,
        };
        assert_eq!(averages(&one), Ok(expected));
    }

    #[test]
    fn weighs_by_time_and_by_volume() {
        // A price of 1 for one second, then of 2 for three seconds. The plain average of
        // the two would be 1.5.
        let ledgers: &[(u64, &[(u64, u64)])] =
            &[(1_000, &[(900, 900)]), (2_000, &[(100, 200)]), (5_000, &[])];
        let twap = ONE * 7 / 4;
        let vwap = ONE * 11 / 10;
        assert_eq!(prices(ledgers), Ok((twap, vwap)));
    }

    #[test]
    fn counts_milliseconds() {
        // 1 for 1 ms, 3 for 999 ms.
        let ledgers: &[(u64, &[(u64, u64)])] = &[(7, &[(1, 1)]), (8, &[(1, 3)]), (1_007, &[])];
        assert_eq!(prices(ledgers).unwrap().0, ONE * 2_998 / 1_000);
    }

    #[test]
    fn takes_one_price_from_all_trades_of_a_ledger() {
        // They close together, so no time passes between them. Their volumes decide.
        let expected = Ok((ONE * 13 / 10, ONE * 13 / 10));
        let in_order: &[(u64, &[(u64, u64)])] = &[(1_000, &[(7, 7), (3, 6)]), (2_000, &[])];
        let reversed: &[(u64, &[(u64, u64)])] = &[(1_000, &[(3, 6), (7, 7)]), (2_000, &[])];
        assert_eq!(prices(in_order), expected);
        assert_eq!(prices(reversed), expected);
    }

    #[test]
    fn keeps_the_last_price_while_nothing_is_traded() {
        // 1 for 4 seconds, through two empty ledgers, and then 5 for 1 second.
        let ledgers: &[(u64, &[(u64, u64)])] = &[
            (1_000, &[(1, 1)]),
            (2_000, &[]),
            (4_000, &[]),
            (5_000, &[(1, 5)]),
            (6_000, &[]),
        ];
        assert_eq!(prices(ledgers).unwrap().0, ONE * 9 / 5);
    }

    #[test]
    fn begins_with_the_first_trade() {
        let averages = averages(&ledgers(&[
            (1_000, &[]),
            (2_000, &[]),
            (3_000, &[(1, 2)]),
            (4_000, &[]),
        ]))
        .unwrap();
        // Not 0 before the first trade, and not 2 either: nobody had paid that yet.
        assert_eq!(averages.twap, ONE * 2);
        assert_eq!(averages.twap_start_ms, 3_000);
        assert_eq!(averages.twap_end_ms, 4_000);
    }

    #[test]
    fn counts_the_last_ledger_by_volume_only() {
        // No time passes after it.
        let ledgers: &[(u64, &[(u64, u64)])] = &[(1_000, &[(1, 1)]), (2_000, &[(1, 3)])];
        assert_eq!(prices(ledgers), Ok((ONE, ONE * 2)));
    }

    #[test]
    fn refuses_a_range_without_trades() {
        assert_eq!(prices(&[]), Err(Error::NoTrades));
        assert_eq!(prices(&[(1_000, &[])]), Err(Error::NoTrades));
        assert_eq!(prices(&[(1_000, &[]), (2_000, &[])]), Err(Error::NoTrades));
    }

    #[test]
    fn refuses_a_range_in_which_no_time_passes() {
        assert_eq!(prices(&[(1_000, &[(1, 1)])]), Err(Error::NoTime));
        assert_eq!(
            prices(&[(1_000, &[]), (2_000, &[(1, 1)])]),
            Err(Error::NoTime)
        );
    }

    #[test]
    fn refuses_ledgers_that_do_not_close_one_after_the_other() {
        for second in [1_000, 999, 0] {
            for first in [&[(1, 1)][..], &[]] {
                let ledgers: &[(u64, &[(u64, u64)])] =
                    &[(1_000, first), (second, &[(1, 1)]), (3_000, &[])];
                assert_eq!(prices(ledgers), Err(Error::BadCloseTime(2)), "{second}");
            }
        }
    }

    #[test]
    fn rounds_down() {
        // 2/3 is 0.666..., and its last digit would be a 7 if it were rounded up.
        let ledgers: &[(u64, &[(u64, u64)])] = &[(1_000, &[(3, 2)]), (2_000, &[])];
        let two_thirds = 66_666_666_666_666;
        assert_eq!(prices(ledgers), Ok((two_thirds, two_thirds)));
        // 1 for 2 ms and 10^-14 more for 1 ms: a third of 10^-14 is lost.
        let ledgers: &[(u64, &[(u64, u64)])] = &[
            (1, &[(ONE as u64, ONE as u64)]),
            (3, &[(ONE as u64, ONE as u64 + 1)]),
            (4, &[]),
        ];
        assert_eq!(prices(ledgers), Ok((ONE, ONE)));
    }

    #[test]
    fn counts_the_smallest_trades() {
        let ledgers: &[(u64, &[(u64, u64)])] = &[(1_000, &[(1, 1), (1, 2), (1, 3)]), (2_000, &[])];
        assert_eq!(prices(ledgers), Ok((ONE * 2, ONE * 2)));
    }

    #[test]
    fn takes_the_largest_amounts_stellar_has() {
        const MOST: u64 = i64::MAX as u64;
        let ledgers: &[(u64, &[(u64, u64)])] = &[(1_000, &[(MOST, MOST), (1, MOST)]), (2_000, &[])];
        // 2 * (2^63 - 1) / 2^63 = 2 - 2^-62, which rounds to 1.99999999999999.
        assert_eq!(prices(ledgers), Ok((2 * ONE - 1, 2 * ONE - 1)));
        // The highest price there can be: everything for the smallest unit.
        let ledgers: &[(u64, &[(u64, u64)])] = &[(1_000, &[(1, MOST)]), (2_000, &[])];
        let price = u128::from(MOST) * ONE;
        assert_eq!(prices(ledgers), Ok((price, price)));
    }

    #[test]
    fn refuses_numbers_that_get_too_large() {
        const MOST: u64 = i64::MAX as u64;
        // At that price, the sum for the TWAP is too large after 369 seconds.
        let price = u128::from(MOST) * ONE;
        let longest = u64::try_from(u128::MAX / price).unwrap();
        let just_right: &[(u64, &[(u64, u64)])] = &[(0, &[(1, MOST)]), (longest, &[])];
        assert_eq!(prices(just_right), Ok((price, price)));
        let too_long: &[(u64, &[(u64, u64)])] = &[(0, &[(1, MOST)]), (longest + 1, &[])];
        assert_eq!(prices(too_long), Err(Error::Overflow));
        // 400,000 trades of everything there is: too large before the division.
        let many = vec![(MOST, MOST); 400_000];
        let too_much: &[(u64, &[(u64, u64)])] = &[(0, &many), (1, &[])];
        assert_eq!(prices(too_much), Err(Error::Overflow));
    }
}
