//! What the price guest can be given, and what has to come out of it. One list for the
//! library (`prices.rs`) and for the guest (`host/tests/price_guest.rs`).
//!
//! Real ledgers come first. What they do not show is in ledgers invented here, which are
//! properly signed by invented validators.

use std::fs;

use price_journal::PriceJournal;
use sdex_prices::{asset, asset_id, Error, Request, Trade};
use serde_json::Value;
use sha2::{Digest, Sha256};
use stellar_auth::{Evidence, Ledger, PROTOCOL};
use stellar_xdr::{
    Hash, InnerTransactionResultResult, LedgerHeader, Limits, ReadXdr, StellarValue,
    StellarValueExt, StellarValueProposedMsValue, StellarValueSignedMsValue, TimePoint,
    TimePointMs, TransactionResultResult, TransactionResultSet, WriteXdr,
};

#[allow(dead_code)] // Only some of its functions are used here.
#[path = "../../../stellar-auth/tests/made_up/mod.rs"]
pub mod made_up;
#[path = "../../../stellar-archive/tests/real/mod.rs"]
mod real;
#[allow(dead_code)]
#[path = "../results/mod.rs"]
pub mod results;

use made_up::LEDGER;
use results::*;

pub struct Case {
    pub name: String,
    pub input: Vec<u8>,
    pub outcome: Result<PriceJournal, Error>,
}

/// The number for a price of 1.
const ONE: u128 = 100_000_000_000_000;

// --- Real ledgers ---

/// The ledgers of a network in `test-data/`, what the guest has to publish about the price
/// of XLM in USDC there, and the trades behind it. Another program worked both out.
pub struct Market {
    pub input: Vec<u8>,
    pub journal: Vec<u8>,
    /// Each trade with the number of its ledger.
    pub trades: Vec<(u32, Trade)>,
}

pub fn market(network: &str) -> Market {
    let path = format!("test-data/{network}/prices.json");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut folders = root.ancestors().map(|folder| folder.join(&path));
    let file = folders.find(|file| file.is_file()).unwrap();
    let json: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    let id = |field: &str| asset(json[field].as_str().unwrap()).unwrap();
    let trade = |trade: &Value| {
        let number = |field: &str| u32::try_from(trade[field].as_u64().unwrap()).unwrap();
        let amount = |field: &str| trade[field].as_str().unwrap().parse().unwrap();
        let found = Trade {
            transaction: number("transaction"),
            operation: number("operation"),
            fill: number("fill"),
            base_amount: amount("base_amount"),
            quote_amount: amount("quote_amount"),
            base_sold: trade["base_sold"].as_bool().unwrap(),
        };
        (number("ledger"), found)
    };
    let request = Request {
        base: id("base"),
        quote: id("quote"),
        evidence: &real::ledgers(network).0,
    };
    Market {
        input: request.encode(),
        journal: hex::decode(json["journal"].as_str().unwrap()).unwrap(),
        trades: json["trades"]
            .as_array()
            .unwrap()
            .iter()
            .map(trade)
            .collect(),
    }
}

/// Asks for the price of another pair in the same ledgers.
fn with_pair(input: &[u8], base: &str, quote: &str) -> Vec<u8> {
    let request = Request {
        base: asset(base).unwrap(),
        quote: asset(quote).unwrap(),
        ..Request::decode(input).unwrap()
    };
    request.encode()
}

/// Changes the evidence, and leaves the pair as it is.
fn with_evidence(input: &[u8], change: impl FnOnce(&mut Evidence)) -> Vec<u8> {
    let request = Request::decode(input).unwrap();
    let mut evidence = Evidence::decode(request.evidence).unwrap();
    change(&mut evidence);
    let evidence = &evidence.encode();
    Request {
        evidence,
        ..request
    }
    .encode()
}

/// Changes the results of one ledger.
fn with_results(
    input: &[u8],
    ledger: usize,
    change: impl FnOnce(&mut Vec<stellar_xdr::TransactionResultPair>),
) -> Vec<u8> {
    with_evidence(input, |evidence| {
        let bytes = evidence.ledgers[ledger].results.to_mut();
        let set = TransactionResultSet::from_xdr(&*bytes, Limits::none()).unwrap();
        let mut results = set.results.to_vec();
        change(&mut results);
        let results = results.try_into().unwrap();
        *bytes = TransactionResultSet { results }
            .to_xdr(Limits::none())
            .unwrap();
    })
}

const TESTNET_USDC: &str = "USDC:GCZC3VUBR5SJSBTC5LNOBCL6YXEHORPVN3NWYT4MSBTJJ25VYM2X66YU";
const OTHER_TESTNET_USDC: &str = "USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5";
const USDC: &str = "USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN";
const BTC: &str = "BTC:GDPJALI4AZKUU2W426U5WKMAT6CN3AJRPIIRYR2YM54TL2GDWO5O2MZM";

fn real_cases() -> Vec<Case> {
    let case = |name: &str, input, outcome| Case {
        name: name.to_owned(),
        input,
        outcome,
    };
    let [testnet, pubnet] = ["testnet", "pubnet"].map(market);
    let [on_testnet, on_pubnet] =
        [&testnet, &pubnet].map(|market| PriceJournal::decode(&market.journal).unwrap());
    let first = |journal: &PriceJournal| journal.start_ledger;
    let forged = |ledger| Err(Error::Evidence(stellar_auth::Error::WrongResults(ledger)));
    let mut cases = vec![
        case("testnet", testnet.input.clone(), Ok(on_testnet)),
        case("mainnet", pubnet.input.clone(), Ok(on_pubnet)),
        case(
            "testnet, with the pair turned around",
            with_pair(&testnet.input, TESTNET_USDC, "native"),
            Ok(PriceJournal {
                base: on_testnet.quote,
                quote: on_testnet.base,
                base_volume: 1_435_800_000,
                quote_volume: 5_714_483_577,
                twap: 5_714_483_577 * ONE / 1_435_800_000,
                vwap: 5_714_483_577 * ONE / 1_435_800_000,
                ..on_testnet
            }),
        ),
        case(
            // One trade less. Those of the last ledger count by volume only.
            "mainnet, without the first ledger",
            with_evidence(&pubnet.input, |evidence| drop(evidence.ledgers.remove(0))),
            Ok(PriceJournal {
                start_ledger: 66_220_071,
                twap_start_ms: 1_798_391_833_303,
                trade_count: 4,
                base_volume: 1_078_677 + 371_667 + 230_148 + 2_231_807,
                quote_volume: 123_654 + 42_606 + 26_383 + 255_843,
                twap: 123_654 * ONE / 1_078_677,
                vwap: 448_486 * ONE / 3_912_299,
                ..on_pubnet
            }),
        ),
        case(
            // Traded in the last ledger only, by a liquidity pool.
            "testnet, another issuer's USDC",
            with_pair(&testnet.input, "native", OTHER_TESTNET_USDC),
            Err(Error::NoTime),
        ),
        case(
            // Four offers are listed, and none of them gave or got anything.
            "mainnet, a pair whose offers were only deleted",
            with_pair(&pubnet.input, BTC, USDC),
            Err(Error::NoTrades),
        ),
        case(
            "mainnet, the last ledger alone",
            with_evidence(&pubnet.input, |evidence| drop(evidence.ledgers.drain(..3))),
            Err(Error::NoTime),
        ),
        case(
            "the amount of a real trade is changed",
            with_evidence(&testnet.input, |evidence| {
                let amount = 1_435_800_000u64.to_be_bytes();
                let results = evidence.ledgers[0].results.to_mut();
                let at = results.windows(8).position(|bytes| bytes == amount);
                results[at.unwrap() + 7] ^= 1;
            }),
            forged(first(&on_testnet)),
        ),
        case(
            "a real trade is listed twice",
            with_results(&testnet.input, 0, |results| {
                results.push(results[testnet.trades[0].1.transaction as usize - 1].clone())
            }),
            forged(first(&on_testnet)),
        ),
        case(
            "a real trade is left out",
            with_results(&testnet.input, 0, |results| {
                results.remove(testnet.trades[0].1.transaction as usize - 1);
            }),
            forged(first(&on_testnet)),
        ),
        case(
            "a real transaction that failed is made a success",
            with_results(&pubnet.input, 0, |results| {
                let mut all = results.iter_mut().map(|pair| &mut pair.result.result);
                let (failed, operations) = all
                    .find_map(|result| match result {
                        TransactionResultResult::TxFailed(operations) => {
                            let operations = operations.clone();
                            Some((result, operations))
                        }
                        _ => None,
                    })
                    .unwrap();
                *failed = TransactionResultResult::TxSuccess(operations);
            }),
            forged(first(&on_pubnet)),
        ),
        case(
            "a ledger is there twice",
            with_evidence(&testnet.input, |evidence| {
                evidence.ledgers.insert(1, evidence.ledgers[0].clone())
            }),
            Err(Error::Evidence(stellar_auth::Error::BrokenChain(first(
                &on_testnet,
            )))),
        ),
        case(
            "the older guest's input, without a pair",
            real::ledgers("testnet").0,
            Err(Error::NotAnAsset),
        ),
        case(
            "an input that ends inside the pair",
            testnet.input[..95].to_vec(),
            Err(Error::Truncated),
        ),
        case(
            "the price of an asset in itself",
            [&testnet.input[48..96], &testnet.input[48..]].concat(),
            Err(Error::SameAsset),
        ),
    ];
    // Whatever the older guest refuses, this one refuses too.
    let request = Request::decode(&testnet.input).unwrap();
    for attack in real::attacks(request.evidence) {
        let evidence = &attack.input;
        cases.push(case(
            attack.name,
            Request {
                evidence,
                ..request
            }
            .encode(),
            Err(Error::Evidence(attack.refusal)),
        ));
    }
    cases
}

// --- Invented ledgers ---

/// When the first of them closes.
const START: u64 = 1_800_000_000_000;

/// What the header says about when the ledger closed: this long after `START`.
fn at(milliseconds: u64) -> StellarValue {
    let close_time_ms = START + milliseconds;
    StellarValue {
        close_time: TimePoint(close_time_ms / 1000),
        ext: StellarValueExt::SignedMs(StellarValueSignedMsValue {
            close_time_ms: TimePointMs(close_time_ms),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// The guest's input about these ledgers, each given by when it closed and its results. It
/// asks for the price of XLM in the first issuer's USD.
fn invented(ledgers: Vec<(StellarValue, Vec<u8>)>) -> Vec<u8> {
    let mut parent = [0; 32];
    let ledgers: Vec<Ledger> = (LEDGER..)
        .zip(ledgers)
        .map(|(ledger_seq, (scp_value, results))| {
            let header = made_up::xdr(&LedgerHeader {
                ledger_version: PROTOCOL,
                previous_ledger_hash: Hash(parent),
                scp_value,
                tx_set_result_hash: Hash(Sha256::digest(&results).into()),
                ledger_seq,
                ..Default::default()
            });
            parent = Sha256::digest(&header).into();
            Ledger {
                header: header.into(),
                results: results.into(),
            }
        })
        .collect();
    let signed = made_up::input(|votes| {
        for statement in &mut votes.statements {
            statement.slot_index = u64::from(LEDGER) + ledgers.len() as u64;
        }
        votes.vote_for_tx_set(made_up::tx_set_on(parent));
    });
    let mut evidence = Evidence::decode(&signed).unwrap();
    evidence.ledgers = ledgers;
    let request = Request {
        base: asset_id(&XLM),
        quote: asset_id(&usd(1)),
        evidence: &evidence.encode(),
    };
    request.encode()
}

/// Results with one transaction, which was matched with these.
fn trading(claims: Vec<stellar_xdr::ClaimAtom>) -> Vec<u8> {
    encode(vec![succeeded(vec![sell(claims)])])
}

/// 20 XLM for 5 USD, a price of 0.25.
fn quarter() -> stellar_xdr::ClaimAtom {
    offer((20, XLM), (5, usd(1)))
}

fn nothing() -> Vec<u8> {
    encode(vec![])
}

/// What has to be published about invented ledgers.
struct Averages {
    /// In milliseconds after `START`.
    twap_start: u64,
    twap_end: u64,
    trades: u32,
    xlm: u128,
    usd: u128,
    twap: u128,
    vwap: u128,
}

fn accepted(name: &str, ledgers: Vec<(StellarValue, Vec<u8>)>, averages: Averages) -> Case {
    let input = invented(ledgers);
    let request = Request::decode(&input).unwrap();
    let checked = stellar_auth::check(request.evidence).unwrap();
    let journal = PriceJournal {
        network_id: checked.network_id,
        quorum_set_hash: checked.quorum_set_hash,
        checkpoint_id: checked.checkpoint_id,
        start_ledger: checked.start_ledger,
        end_ledger: checked.end_ledger,
        base: request.base,
        quote: request.quote,
        twap_start_ms: START + averages.twap_start,
        twap_end_ms: START + averages.twap_end,
        trade_count: averages.trades,
        base_volume: averages.xlm,
        quote_volume: averages.usd,
        twap: averages.twap,
        vwap: averages.vwap,
    };
    Case {
        name: name.to_owned(),
        input,
        outcome: Ok(journal),
    }
}

fn invented_ledgers_with_a_price() -> Vec<Case> {
    // What is left when only the trade of 20 XLM for 5 USD counts.
    let only_quarter = || Averages {
        twap_start: 0,
        twap_end: 5_000,
        trades: 1,
        xlm: 20,
        usd: 5,
        twap: ONE / 4,
        vwap: ONE / 4,
    };
    let next_to_quarter = |name, results| {
        let ledgers = vec![(at(0), results), (at(5_000), nothing())];
        accepted(name, ledgers, only_quarter())
    };
    let tenfold = || sell(vec![offer((20, XLM), (50, usd(1)))]);
    vec![
        accepted(
            "prices of 1 for one second and of 2 for three seconds",
            vec![
                (at(0), trading(vec![offer((900, XLM), (900, usd(1)))])),
                (at(1_000), trading(vec![pool((200, usd(1)), (100, XLM))])),
                (at(4_000), nothing()),
            ],
            Averages {
                twap_start: 0,
                twap_end: 4_000,
                trades: 2,
                xlm: 1_000,
                usd: 1_100,
                twap: ONE * 7 / 4,
                vwap: ONE * 11 / 10,
            },
        ),
        accepted(
            "empty ledgers before, between and after two trades",
            vec![
                (at(0), nothing()),
                (at(1_000), trading(vec![offer((1, XLM), (1, usd(1)))])),
                (at(2_000), nothing()),
                (at(4_000), trading(vec![offer((1, XLM), (4, usd(1)))])),
                (at(5_000), nothing()),
            ],
            // 1 for three seconds, 4 for one second, and nothing before that.
            Averages {
                twap_start: 1_000,
                twap_end: 5_000,
                trades: 2,
                xlm: 2,
                usd: 5,
                twap: ONE * 7 / 4,
                vwap: ONE * 5 / 2,
            },
        ),
        accepted(
            "a price that has to be rounded",
            vec![
                (at(0), trading(vec![offer((3, XLM), (2, usd(1)))])),
                (at(5_000), nothing()),
            ],
            // 0.66666666666666|666..., which would end in a 7 if it were rounded up.
            Averages {
                xlm: 3,
                usd: 2,
                twap: 66_666_666_666_666,
                vwap: 66_666_666_666_666,
                ..only_quarter()
            },
        ),
        accepted(
            // Nobody forbids it, and it costs next to nothing. See docs/prices.md.
            "the smallest trade sets the price of a quiet ledger",
            vec![
                (
                    at(0),
                    trading(vec![offer((20_000_000, XLM), (5_000_000, usd(1)))]),
                ),
                (at(5_000), trading(vec![offer((1, XLM), (1, usd(1)))])),
                (at(10_000), nothing()),
            ],
            Averages {
                twap_start: 0,
                twap_end: 10_000,
                trades: 2,
                xlm: 20_000_001,
                usd: 5_000_001,
                twap: ONE * 5 / 8,
                vwap: 25_000_003_749_999,
            },
        ),
        next_to_quarter(
            "transactions and operations that failed",
            encode(vec![
                failed(vec![tenfold()]),
                TransactionResultResult::TxBadSeq,
                fee_bump(
                    false,
                    InnerTransactionResultResult::TxFailed(vec![tenfold()].try_into().unwrap()),
                ),
                fee_bump(false, InnerTransactionResultResult::TxInsufficientBalance),
                succeeded(vec![failed_sell(), payment(), sell(vec![quarter()])]),
            ]),
        ),
        next_to_quarter(
            "a trade whose fee somebody else paid",
            encode(vec![fee_bump(
                true,
                InnerTransactionResultResult::TxSuccess(
                    vec![sell(vec![quarter()])].try_into().unwrap(),
                ),
            )]),
        ),
        next_to_quarter(
            "fills of other assets, and without a price",
            trading(vec![
                offer((20, XLM), (50, usd(2))),
                pool((20, usd(1)), (50, usd(2))),
                offer((0, XLM), (0, usd(1))),
                offer((0, XLM), (3, usd(1))),
                offer((0, usd(1)), (3, XLM)),
                offer((3, XLM), (0, usd(1))),
                offer((3, usd(1)), (0, XLM)),
                quarter(),
            ]),
        ),
        accepted(
            // Stellar can drop a ledger's transactions. It closes like any other then.
            "a ledger whose transactions were dropped",
            vec![(at(0), trading(vec![quarter()])), {
                let mut value = at(5_000);
                value.ext = StellarValueExt::EmptyTxSetMs(StellarValueProposedMsValue {
                    close_time_ms: TimePointMs(START + 5_000),
                    ..Default::default()
                });
                (value, nothing())
            }],
            only_quarter(),
        ),
    ]
}

fn invented_ledgers_without_a_price() -> Vec<Case> {
    let refused = |name: &str, ledgers, refusal| Case {
        name: name.to_owned(),
        input: invented(ledgers),
        outcome: Err(refusal),
    };
    // The first ledger is the one that matters, and an empty one follows.
    let first = |name, results, refusal| {
        let ledgers = vec![(at(0), results), (at(5_000), nothing())];
        refused(name, ledgers, refusal)
    };
    // Two ledgers, of which the second closes at another time.
    let second = |name, value, refusal| {
        let ledgers = vec![(at(0), trading(vec![quarter()])), (value, nothing())];
        refused(name, ledgers, refusal)
    };
    let with = |mut value: StellarValue, change: &dyn Fn(&mut StellarValue)| {
        change(&mut value);
        value
    };
    let cut = |results: Vec<u8>| results[..results.len() - 1].to_vec();
    let longer = |results: Vec<u8>| [results, vec![0; 4]].concat();
    vec![
        first("no trades", nothing(), Error::NoTrades),
        first(
            "only trades that failed",
            encode(vec![failed(vec![sell(vec![quarter()])])]),
            Error::NoTrades,
        ),
        first(
            "only trades of another issuer's USD",
            trading(vec![offer((20, XLM), (5, usd(2)))]),
            Error::NoTrades,
        ),
        first(
            "only fills that gave no XLM",
            trading(vec![offer((0, XLM), (5, usd(1)))]),
            Error::NoTrades,
        ),
        first(
            "only fills that cost no USD",
            trading(vec![offer((20, XLM), (0, usd(1)))]),
            Error::NoTrades,
        ),
        first(
            "a fill as it was written before protocol 18",
            trading(vec![quarter(), old_offer((20, XLM), (5, usd(1)))]),
            Error::OldFill(LEDGER),
        ),
        first(
            "an amount below zero",
            trading(vec![quarter(), offer((-20, XLM), (5, usd(1)))]),
            Error::NegativeAmount(LEDGER),
        ),
        first(
            "a failed transaction in a fee bump that succeeded",
            encode(vec![fee_bump(
                true,
                InnerTransactionResultResult::TxFailed(
                    vec![sell(vec![quarter()])].try_into().unwrap(),
                ),
            )]),
            Error::Malformed(LEDGER),
        ),
        first(
            "results that end too early",
            cut(trading(vec![quarter()])),
            Error::Malformed(LEDGER),
        ),
        first(
            "results with bytes left over",
            longer(trading(vec![quarter()])),
            Error::Malformed(LEDGER),
        ),
        second("no time passes", at(0), Error::BadCloseTime(LEDGER + 1)),
        second(
            "time runs backwards",
            with(at(0), &|value| {
                let earlier = at(0);
                value.close_time = TimePoint(earlier.close_time.0 - 1);
                value.ext = StellarValueExt::SignedMs(StellarValueSignedMsValue {
                    close_time_ms: TimePointMs(START - 1),
                    ..Default::default()
                });
            }),
            Error::BadCloseTime(LEDGER + 1),
        ),
        second(
            "a closing time in seconds only",
            with(at(5_000), &|value| {
                value.ext = StellarValueExt::Signed(Default::default());
            }),
            Error::BadCloseTime(LEDGER + 1),
        ),
        second(
            "dropped transactions, and a closing time in seconds only",
            with(at(5_000), &|value| {
                value.ext = StellarValueExt::EmptyTxSet(Default::default());
            }),
            Error::BadCloseTime(LEDGER + 1),
        ),
        second(
            "seconds and milliseconds that disagree",
            with(at(5_000), &|value| value.close_time.0 += 1),
            Error::BadCloseTime(LEDGER + 1),
        ),
        refused(
            "a single ledger",
            vec![(at(0), trading(vec![quarter()]))],
            Error::NoTime,
        ),
        refused(
            "trades in the last ledger only",
            vec![(at(0), nothing()), (at(5_000), trading(vec![quarter()]))],
            Error::NoTime,
        ),
        refused(
            // The highest price Stellar can have, for one second too long.
            "a sum that is too large",
            vec![
                (at(0), trading(vec![offer((1, XLM), (i64::MAX, usd(1)))])),
                (at(369_000), nothing()),
            ],
            Error::Overflow,
        ),
    ]
}

/// All of them. The mainnet ones take the longest.
pub fn all() -> Vec<Case> {
    let mut cases = real_cases();
    cases.extend(invented_ledgers_with_a_price());
    cases.extend(invented_ledgers_without_a_price());
    cases
}
