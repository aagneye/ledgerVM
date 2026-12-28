//! Gives the whole price calculation changed real inputs, random bytes and invented trades.
//! The properties:
//!
//! 1. **Never a wrong price.** A changed input gives the journal of the original, or is
//!    refused. There are two honest exceptions, and each is checked exactly: another pair gives
//!    a journal that names that pair, and the last of the ledgers without the first ones give
//!    the price of just those, and say so.
//! 2. **Never a panic.** `check` promises an error.
//! 3. For any trades, the journal is what a second, simpler calculation gives.
//!
//! `LEDGERVM_FUZZ_ROUNDS` sets how long it runs, and `LEDGERVM_FUZZ_SEED` where it starts. A
//! failure names its seed and round.

use std::panic::{catch_unwind, AssertUnwindSafe};

use price_journal::PriceJournal;
use sdex_prices::{asset_id, check, Error, Request};
use sha2::{Digest, Sha256};
use stellar_auth::{Evidence, Ledger, PROTOCOL};
use stellar_xdr::{
    Asset, ClaimAtom, Hash, InnerTransactionResultResult, LedgerHeader, Limits,
    ManageBuyOfferResult, ManageSellOfferResult, OperationResult, OperationResultTr,
    PathPaymentStrictReceiveResult, PathPaymentStrictReceiveResultSuccess,
    PathPaymentStrictSendResult, PathPaymentStrictSendResultSuccess, ReadXdr, StellarValue,
    StellarValueExt, StellarValueSignedMsValue, TimePoint, TimePointMs, TransactionResultResult,
};

#[allow(dead_code)] // Only `market` is used here.
mod cases;
#[path = "../../price-journal/tests/random/mod.rs"]
mod random;

use cases::made_up;
use cases::results::*;
use random::{rounds, Random};

/// Property 2.
fn never_panics(input: &[u8], what: &str) -> Result<PriceJournal, Error> {
    catch_unwind(AssertUnwindSafe(|| check(input))).unwrap_or_else(|_| panic!("a panic: {what}"))
}

/// Property 1, for an input made from `original` by changing bytes.
fn refused_or_true(input: &[u8], original: &PriceJournal, what: &str) {
    let Ok(journal) = never_panics(input, what) else {
        return;
    };
    let pair = (original.base, original.quote);
    if (journal.base, journal.quote) == pair {
        assert_eq!(journal, *original, "a wrong price: {what}");
        return;
    }
    // Somebody asked about another pair. It says which, and the ledgers are the same ones.
    assert_eq!(
        [journal.base, journal.quote].concat(),
        input[..96],
        "{what}"
    );
    let about = |j: &PriceJournal| {
        let hashes = (j.network_id, j.quorum_set_hash, j.checkpoint_id);
        (hashes, j.start_ledger, j.end_ledger, j.twap_end_ms)
    };
    assert_eq!(about(&journal), about(original), "{what}");
}

/// Changes a few bytes, as a fuzzer would.
fn change(input: &mut Vec<u8>, random: &mut Random) {
    for _ in 0..=random.below(3) {
        let length = input.len();
        if length < 8 {
            return;
        }
        let at = random.below(length);
        let some = 1 + random.below(64.min(length - at));
        match random.below(9) {
            0 | 1 => input[at] ^= 1 << random.below(8),
            2 => input[at] = random.next() as u8,
            // A length, a count or a kind: XDR keeps them at every fourth byte.
            3 | 4 => {
                let at = random.below(length / 4) * 4;
                let number = match random.below(6) {
                    0 => 0,
                    1 => 1,
                    2 => u32::MAX,
                    3 => i32::MAX as u32,
                    4 => length as u32,
                    _ => random.below(64) as u32,
                };
                input[at..at + 4].copy_from_slice(&number.to_be_bytes());
            }
            5 => drop(input.drain(at..at + some)),
            6 => {
                let copy = input[at..at + some].to_vec();
                let to = random.below(length);
                input.splice(to..to, copy);
            }
            7 => {
                let copy = input[at..at + some].to_vec();
                let to = random.below(length - some + 1);
                input[to..to + some].copy_from_slice(&copy);
            }
            _ => match random.below(2) {
                0 => input.truncate(at),
                _ => input.extend((0..some).map(|_| random.next() as u8)),
            },
        }
    }
}

#[test]
fn changed_bytes_never_give_a_wrong_price() {
    let mut random = Random::from_env();
    for (network, rounds) in [("testnet", rounds(3_000)), ("pubnet", rounds(3_000) / 10)] {
        let real = cases::market(network).input;
        let original = check(&real).unwrap();
        for round in 0..rounds {
            let seed = random.0;
            let mut input = real.clone();
            change(&mut input, &mut random);
            // Most changes to the ledgers break a hash. These break what is hashed less often.
            let what = format!("{network}, seed {seed}, round {round}");
            refused_or_true(&input, &original, &what);
        }
    }
}

/// Changes inside one part at a time, with the lengths around it put right again, so that they
/// get past the outer format.
#[test]
fn changed_parts_never_give_a_wrong_price() {
    let mut random = Random::from_env();
    let real = cases::market("testnet").input;
    let original = check(&real).unwrap();
    let request = Request::decode(&real).unwrap();
    for round in 0..rounds(3_000) {
        let seed = random.0;
        let mut evidence = Evidence::decode(request.evidence).unwrap();
        let ledger = random.below(evidence.ledgers.len());
        let vote = random.below(evidence.envelopes.len());
        let part = match random.below(5) {
            0 => &mut evidence.quorum_set,
            1 => &mut evidence.tx_set,
            2 => &mut evidence.envelopes[vote],
            3 => &mut evidence.ledgers[ledger].header,
            _ => &mut evidence.ledgers[ledger].results,
        };
        change(part.to_mut(), &mut random);
        let input = Request {
            evidence: &evidence.encode(),
            ..request
        };
        let what = format!("seed {seed}, round {round}");
        refused_or_true(&input.encode(), &original, &what);
    }
}

/// Any choice of the real ledgers and votes, in any order. Only the last ledgers without the
/// first ones, with all votes, may give a price: that of just those ledgers.
#[test]
fn other_ledgers_or_votes_never_give_a_wrong_price() {
    let mut random = Random::from_env();
    for (network, rounds) in [("testnet", rounds(1_000)), ("pubnet", rounds(1_000) / 10)] {
        let market = cases::market(network);
        let request = Request::decode(&market.input).unwrap();
        let real = Evidence::decode(request.evidence).unwrap();
        let original = check(&market.input).unwrap();
        let count = real.ledgers.len();
        for round in 0..rounds {
            let what = format!("{network}, seed {}, round {round}", random.0);
            let mut choose = |count: usize, all: bool| -> Vec<usize> {
                match (all, random.below(3)) {
                    (true, _) => (0..count).collect(),
                    (_, 0) => (random.below(count)..count).collect(),
                    _ => (0..random.below(count + 2))
                        .map(|_| random.below(count))
                        .collect(),
                }
            };
            let ledgers = choose(count, round % 4 == 0);
            let votes = choose(real.envelopes.len(), round % 4 != 0);
            let evidence = Evidence {
                ledgers: ledgers.iter().map(|&at| real.ledgers[at].clone()).collect(),
                envelopes: votes.iter().map(|&at| real.envelopes[at].clone()).collect(),
                ..real.clone()
            };
            let input = Request {
                evidence: &evidence.encode(),
                ..request
            };
            let found = never_panics(&input.encode(), &what);

            let first = count - ledgers.len().min(count);
            let last_ones = !ledgers.is_empty() && ledgers.iter().copied().eq(first..count);
            // The host picks the fewest votes that are enough, so each of them is needed.
            let all_votes = votes.iter().copied().eq(0..real.envelopes.len());
            if !last_ones || !all_votes {
                assert!(found.is_err(), "accepted {ledgers:?} and {votes:?}: {what}");
                continue;
            }
            let start = original.start_ledger + first as u32;
            let known: Vec<Known> = (start..)
                .zip(&real.ledgers[first..])
                .map(|(number, ledger)| Known {
                    close_time_ms: close_time_ms(&ledger.header),
                    trades: (market.trades.iter())
                        .filter(|(ledger, _)| *ledger == number)
                        .map(|(_, t)| (t.base_amount.into(), t.quote_amount.into()))
                        .collect(),
                })
                .collect();
            assert_eq!(numbers(&found), expected(&known), "{what}");
            if let Ok(found) = found {
                assert_eq!(found.start_ledger, start, "{what}");
                assert_eq!(found.end_ledger, original.end_ledger, "{what}");
                assert_eq!(found.checkpoint_id, original.checkpoint_id, "{what}");
            }
        }
    }
}

#[test]
fn random_bytes_are_refused() {
    let mut random = Random::from_env();
    let real = cases::market("testnet").input;
    for round in 0..rounds(3_000) * 10 {
        let what = format!("seed {}, round {round}", random.0);
        // Behind nothing, behind a real pair, or behind a real pair and network.
        let real_part = [0, 96, 128][random.below(3)];
        let mut input = real[..real_part].to_vec();
        for _ in 0..random.below(100) {
            // Mostly small numbers, so that some lengths and counts fit.
            let number = match random.below(4) {
                0 => random.next() as u32,
                _ => random.below(16) as u32,
            };
            input.extend(number.to_be_bytes());
        }
        input.truncate(input.len() - random.below(4).min(input.len()));
        assert!(never_panics(&input, &what).is_err(), "accepted: {what}");
    }
}

// --- Invented trades, against a second calculation ---

/// What is known about a ledger: when it closed, and its trades as amounts of base and quote.
struct Known {
    close_time_ms: u64,
    trades: Vec<(u128, u128)>,
}

/// TWAP start and end, trades, both volumes, TWAP and VWAP.
type Numbers = (u64, u64, u32, u128, u128, u128, u128);

fn numbers(found: &Result<PriceJournal, Error>) -> Result<Numbers, Error> {
    found.map(|j| {
        let times = (j.twap_start_ms, j.twap_end_ms, j.trade_count);
        let volumes = (j.base_volume, j.quote_volume);
        (
            times.0, times.1, times.2, volumes.0, volumes.1, j.twap, j.vwap,
        )
    })
}

/// As docs/prices.md says it, and as plainly as possible: a list of prices with the time each
/// one held. Not for numbers that are too large.
fn expected(ledgers: &[Known]) -> Result<Numbers, Error> {
    let price = |trades: &[(u128, u128)]| {
        let (base, quote) = trades.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        (quote * 100_000_000_000_000 / base, base, quote)
    };
    let all: Vec<_> = ledgers.iter().flat_map(|l| l.trades.clone()).collect();
    if all.is_empty() {
        return Err(Error::NoTrades);
    }
    let end = ledgers.last().unwrap().close_time_ms;
    let traded: Vec<_> = ledgers.iter().filter(|l| !l.trades.is_empty()).collect();
    let start = traded[0].close_time_ms;
    if start == end {
        return Err(Error::NoTime);
    }
    let until = traded.iter().skip(1).map(|l| l.close_time_ms).chain([end]);
    let weighted: u128 = (traded.iter().zip(until))
        .map(|(l, until)| price(&l.trades).0 * u128::from(until - l.close_time_ms))
        .sum();
    let (vwap, base, quote) = price(&all);
    let twap = weighted / u128::from(end - start);
    Ok((start, end, all.len() as u32, base, quote, twap, vwap))
}

fn close_time_ms(header: &[u8]) -> u64 {
    let header = LedgerHeader::from_xdr(header, Limits::none()).unwrap();
    match header.scp_value.ext {
        StellarValueExt::SignedMs(ext) => ext.close_time_ms.0,
        other => panic!("not a time in milliseconds: {other:?}"),
    }
}

/// Entries of any two of XLM and two issuers' USD. Those of XLM and the first one's USD, with
/// two amounts, go into `trades` as well if they `count`.
fn claims(random: &mut Random, count: bool, trades: &mut Vec<(u128, u128)>) -> Vec<ClaimAtom> {
    let assets = [XLM, usd(1), usd(2)];
    (0..random.below(4))
        .map(|_| {
            let sold = random.below(3);
            let bought = (sold + 1 + random.below(2)) % 3;
            let mut amount = || match random.below(6) {
                0 => 0,
                1 => 1,
                2 => i64::MAX,
                3 => random.below(10) as i64,
                _ => (random.next() >> (1 + random.below(60))) as i64,
            };
            let (gave, got) = (amount(), amount());
            if count && gave > 0 && got > 0 {
                match (sold, bought) {
                    (0, 1) => trades.push((gave as u128, got as u128)),
                    (1, 0) => trades.push((got as u128, gave as u128)),
                    _ => (),
                }
            }
            let side =
                |amount: i64, which: usize| -> (i64, Asset) { (amount, assets[which].clone()) };
            let kind = if random.below(2) == 0 { offer } else { pool };
            kind(side(gave, sold), side(got, bought))
        })
        .collect()
}

fn operation(random: &mut Random, count: bool, trades: &mut Vec<(u128, u128)>) -> OperationResult {
    use OperationResultTr::*;
    let kind = random.below(7);
    let result = match kind {
        5 => return payment(),
        6 => return failed_sell(),
        _ => claims(random, count, trades),
    };
    OperationResult::OpInner(match kind {
        0 => ManageSellOffer(ManageSellOfferResult::Success(matched(result))),
        1 => CreatePassiveSellOffer(ManageSellOfferResult::Success(matched(result))),
        2 => ManageBuyOffer(ManageBuyOfferResult::Success(matched(result))),
        3 => PathPaymentStrictReceive(PathPaymentStrictReceiveResult::Success(
            PathPaymentStrictReceiveResultSuccess {
                offers: result.try_into().unwrap(),
                ..Default::default()
            },
        )),
        _ => PathPaymentStrictSend(PathPaymentStrictSendResult::Success(
            PathPaymentStrictSendResultSuccess {
                offers: result.try_into().unwrap(),
                ..Default::default()
            },
        )),
    })
}

fn transaction(random: &mut Random, trades: &mut Vec<(u128, u128)>) -> TransactionResultResult {
    let kind = random.below(5);
    let counts = kind < 3;
    let operations: Vec<_> = (0..random.below(4))
        .map(|_| operation(random, counts, trades))
        .collect();
    let inner = |operations: Vec<_>| operations.try_into().unwrap();
    match kind {
        0 | 1 => succeeded(operations),
        2 => fee_bump(
            true,
            InnerTransactionResultResult::TxSuccess(inner(operations)),
        ),
        3 => fee_bump(
            false,
            InnerTransactionResultResult::TxFailed(inner(operations)),
        ),
        _ => failed(operations),
    }
}

/// Properly signed by invented validators: the guest accepts them, and only the hash of their
/// quorum set gives them away.
fn signed(ledgers: &[(u64, Vec<u8>)]) -> Vec<u8> {
    let mut parent = [0; 32];
    let ledgers: Vec<Ledger> = (made_up::LEDGER..)
        .zip(ledgers)
        .map(|(ledger_seq, (close_time_ms, results))| {
            let header = made_up::xdr(&LedgerHeader {
                ledger_version: PROTOCOL,
                previous_ledger_hash: Hash(parent),
                scp_value: StellarValue {
                    close_time: TimePoint(close_time_ms / 1000),
                    ext: StellarValueExt::SignedMs(StellarValueSignedMsValue {
                        close_time_ms: TimePointMs(*close_time_ms),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                tx_set_result_hash: Hash(Sha256::digest(results).into()),
                ledger_seq,
                ..Default::default()
            });
            parent = Sha256::digest(&header).into();
            Ledger {
                header: header.into(),
                results: results.clone().into(),
            }
        })
        .collect();
    let input = made_up::input(|votes| {
        for statement in &mut votes.statements {
            statement.slot_index = u64::from(made_up::LEDGER) + ledgers.len() as u64;
        }
        votes.vote_for_tx_set(made_up::tx_set_on(parent));
    });
    let mut evidence = Evidence::decode(&input).unwrap();
    evidence.ledgers = ledgers;
    Request {
        base: asset_id(&XLM),
        quote: asset_id(&usd(1)),
        evidence: &evidence.encode(),
    }
    .encode()
}

#[test]
fn invented_trades_give_what_a_second_calculation_gives() {
    let mut random = Random::from_env();
    let (mut prices, mut refusals) = (0, 0);
    for round in 0..rounds(3_000) {
        let seed = random.0;
        let mut now = 1_800_000_000_000;
        let (mut ledgers, mut known) = (vec![], vec![]);
        for _ in 0..1 + random.below(6) {
            now += 1 + random.below(10_000) as u64;
            let mut trades = vec![];
            let transactions = (0..random.below(4))
                .map(|_| transaction(&mut random, &mut trades))
                .collect();
            ledgers.push((now, encode(transactions)));
            known.push(Known {
                close_time_ms: now,
                trades,
            });
        }
        let found = never_panics(&signed(&ledgers), &format!("seed {seed}"));
        let expected = expected(&known);
        assert_eq!(numbers(&found), expected, "seed {seed}, round {round}");
        match expected {
            Ok(_) => prices += 1,
            Err(_) => refusals += 1,
        }
    }
    println!("{prices} prices and {refusals} refusals");
    assert!(prices > 0 && refusals > 0, "the test tries only one side");
}
