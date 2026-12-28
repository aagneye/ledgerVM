//! Submits prices, and everything that must be refused.

mod common;

use common::*;
use groth16_verifier::RiscZeroGroth16Verifier;
use price_consumer::{Accepted, Error, Price, PriceConsumerClient};
use price_journal::PriceJournal;
use soroban_sdk::{
    testutils::{Address as _, Events, Ledger},
    Address, Bytes, BytesN, Event,
};

const LARGEST_PRICE: u128 = i128::MAX as u128;

/// A contract with the settings for the mainnet journal, and that journal.
fn mainnet() -> (PriceConsumerClient<'static>, PriceJournal) {
    let (env, config) = setup(MAINNET);
    (deploy(&env, &config), journal(MAINNET))
}

/// What a new contract says to the mainnet journal with one change. The answer must be the
/// same with a verifier that says no: a journal that breaks a rule never gets that far.
fn answer(change: impl Fn(&mut PriceJournal)) -> Result<(), Error> {
    let (consumer, mut journal) = mainnet();
    change(&mut journal);
    let answer = submit_price(&consumer, &journal);

    let (env, mut config) = setup(MAINNET);
    config.verifier = verifier(&env, Answer::Stop);
    let doubted = submit_price(&deploy(&env, &config), &journal);
    assert_eq!(doubted, answer.and(Err(Error::InvalidProof)));
    answer
}

#[test]
fn records_and_publishes_a_real_price() {
    for example in [MAINNET, TESTNET] {
        let (env, mut config) = setup(example);
        // The testnet ledgers closed two minutes later than the others.
        env.ledger().set_timestamp(NOW + 120);
        config.max_age_ms = 180_000;
        let consumer = deploy(&env, &config);
        let journal = journal(example);
        assert_eq!(consumer.latest(), None);

        assert_eq!(submit_price(&consumer, &journal), Ok(()));

        let digest = field(example, "journal_digest").try_into().unwrap();
        let price = Price {
            twap: journal.twap as i128,
            vwap: journal.vwap as i128,
            start_ms: journal.twap_start_ms,
            end_ms: journal.twap_end_ms,
            start_ledger: journal.start_ledger,
            end_ledger: journal.end_ledger,
            trade_count: journal.trade_count,
            base_volume: journal.base_volume,
            quote_volume: journal.quote_volume,
            checkpoint_id: BytesN::from_array(&env, &journal.checkpoint_id),
            journal_digest: BytesN::from_array(&env, &digest),
            accepted_at: 1234,
        };
        let event = Accepted {
            journal_digest: price.journal_digest.clone(),
            price: price.clone(),
        };
        assert_eq!(env.events().all(), [event.to_xdr(&env, &consumer.address)]);
        assert_eq!(consumer.latest(), Some(price));
    }
}

/// Stands in for the verifier, and writes down what it was asked.
mod notebook {
    use soroban_sdk::{contract, contractimpl, Bytes, BytesN, Env};

    #[contract]
    pub struct Notebook;

    #[contractimpl]
    impl Notebook {
        pub fn verify(env: Env, seal: Bytes, image_id: BytesN<32>, journal: BytesN<32>) {
            let question = (seal, image_id, journal);
            env.storage().instance().set(&0, &question);
        }

        pub fn question(env: Env) -> (Bytes, BytesN<32>, BytesN<32>) {
            env.storage().instance().get(&0).unwrap()
        }
    }
}

#[test]
fn asks_the_verifier_about_this_seal_program_and_journal() {
    let (env, mut config) = setup(MAINNET);
    config.verifier = env.register(notebook::Notebook, ());
    let notebook = notebook::NotebookClient::new(&env, &config.verifier);
    let consumer = deploy(&env, &config);
    assert_eq!(submit_price(&consumer, &journal(MAINNET)), Ok(()));

    let (seal, program, digest) = notebook.question();
    assert_eq!(seal, Bytes::from_slice(&env, &field(PROOF, "seal")));
    assert_eq!(program.to_array(), image_id());
    assert_eq!(digest.to_array()[..], field(MAINNET, "journal_digest")[..]);
}

/// Nethermind's issue #22 is about callers that drop the verifier's answer.
#[test]
fn records_only_when_the_verifier_says_a_plain_yes() {
    let (env, mut config) = setup(MAINNET);
    let mut ask = |verifier: Address| {
        config.verifier = verifier;
        let consumer = deploy(&env, &config);
        let answer = submit_price(&consumer, &journal(MAINNET));
        assert_eq!(consumer.latest().is_some(), answer.is_ok());
        answer
    };
    assert_eq!(ask(verifier(&env, Answer::Nothing)), Ok(()));
    for answer in [
        Answer::False,
        Answer::True,
        Answer::UnknownError,
        Answer::Stop,
    ] {
        let refused = ask(verifier(&env, answer));
        assert_eq!(refused, Err(Error::InvalidProof), "{answer:?}");
    }
    let no_contract = Address::generate(&env);
    assert_eq!(ask(no_contract), Err(Error::InvalidProof));
}

/// The real verifier and a real proof, but of another program.
#[test]
fn refuses_the_real_proof_of_another_program() {
    let (env, mut config) = setup(MAINNET);
    config.verifier = env.register(RiscZeroGroth16Verifier, ());
    // Even a contract that expects that very program does not take its journal for a price.
    let tiny_guest = bytes(include_str!("../../../methods/IMAGE_ID"));
    for program in [image_id(), tiny_guest.try_into().unwrap()] {
        config.image_id = BytesN::from_array(&env, &program);
        let consumer = deploy(&env, &config);
        let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
        assert_eq!(submit(&consumer, &seal, &journal), Err(Error::WrongLength));
        // With the journal of a real price, everything fits but the proof.
        let price = field(MAINNET, "journal");
        assert_eq!(submit(&consumer, &seal, &price), Err(Error::InvalidProof));
    }
}

#[test]
fn refuses_seals_for_other_verifiers() {
    let (consumer, _) = mainnet();
    let (seal, journal) = (field(PROOF, "seal"), field(MAINNET, "journal"));
    for selector in [
        [0xe7, 0x1e, 0x66, 0x20], // RISC Zero 3.1.0, whose proofs can be forged
        [0x73, 0xc4, 0x57, 0xba], // RISC Zero 3.0.0
        [0xff, 0xff, 0xff, 0xff], // RISC Zero's development mode, which proves nothing
        [0x2f, 0x34, 0xb7, 0x63],
    ] {
        let seal = [&selector, &seal[4..]].concat();
        assert_eq!(
            submit(&consumer, &seal, &journal),
            Err(Error::WrongSelector)
        );
    }
    for short in [0, 3] {
        assert_eq!(
            submit(&consumer, &seal[..short], &journal),
            Err(Error::WrongSelector)
        );
    }
}

#[test]
fn refuses_journals_of_another_length() {
    let (consumer, _) = mainnet();
    let (seal, journal) = (field(PROOF, "seal"), field(MAINNET, "journal"));
    let long = [&journal[..], &[0; 1000]].concat();
    for length in [0, 1, 4, 108, 291, 293, 1000] {
        assert_eq!(
            submit(&consumer, &seal, &long[..length]),
            Err(Error::WrongLength),
            "{length} bytes"
        );
    }
}

/// Version 1 says nothing about prices, and begins with the same fields.
#[test]
fn refuses_journals_of_version_1() {
    let (consumer, _) = mainnet();
    let seal = field(PROOF, "seal");
    let first = field(
        include_str!("../../../test-data/pubnet/journal.json"),
        "journal",
    );
    assert_eq!(first.len(), 108);
    assert_eq!(submit(&consumer, &seal, &first), Err(Error::WrongLength));
    let mut padded = first.clone();
    padded.resize(PriceJournal::LENGTH, 0);
    assert_eq!(submit(&consumer, &seal, &padded), Err(Error::WrongVersion));
    // The rest of a real price does not help.
    let with_prices = [&first[..], &field(MAINNET, "journal")[108..]].concat();
    assert_eq!(
        submit(&consumer, &seal, &with_prices),
        Err(Error::WrongVersion)
    );
}

/// The fields that must be exactly the expected ones, by their place in the journal.
#[test]
fn refuses_any_changed_byte_in_a_pinned_field() {
    let (consumer, _) = mainnet();
    let (seal, journal) = (field(PROOF, "seal"), field(MAINNET, "journal"));
    for (places, error) in [
        (0..4, Error::WrongVersion),
        (4..36, Error::WrongNetwork),
        (36..68, Error::WrongQuorumSet),
        (108..156, Error::WrongBase),
        (156..204, Error::WrongQuote),
        (288..292, Error::WrongDecimals),
    ] {
        for i in places {
            let mut changed = journal.clone();
            changed[i] ^= 1;
            assert_eq!(submit(&consumer, &seal, &changed), Err(error), "byte {i}");
        }
    }
    assert_eq!(submit(&consumer, &seal, &journal), Ok(()));
}

#[test]
fn refuses_a_price_of_zero() {
    assert_eq!(answer(|journal| journal.twap = 0), Err(Error::ZeroPrice));
    assert_eq!(answer(|journal| journal.vwap = 0), Err(Error::ZeroPrice));
    let smallest = answer(|journal| (journal.twap, journal.vwap) = (1, 1));
    assert_eq!(smallest, Ok(()));
}

#[test]
fn refuses_a_price_that_is_too_large() {
    let prices = |twap, vwap| answer(move |journal| (journal.twap, journal.vwap) = (twap, vwap));
    assert_eq!(prices(LARGEST_PRICE, LARGEST_PRICE), Ok(()));
    for too_large in [LARGEST_PRICE + 1, u128::MAX] {
        assert_eq!(prices(too_large, LARGEST_PRICE), Err(Error::PriceTooLarge));
        assert_eq!(prices(LARGEST_PRICE, too_large), Err(Error::PriceTooLarge));
    }
}

/// The settings allow 100 hundredths of a percent, which is 1%.
#[test]
fn refuses_averages_that_are_too_far_apart() {
    let prices = |twap, vwap| answer(move |journal| (journal.twap, journal.vwap) = (twap, vwap));
    for (vwap, most) in [
        (10_000, 100),
        (19_999, 199), // 1% is 199.99
        (99, 0),
        (LARGEST_PRICE / 2, LARGEST_PRICE / 200),
    ] {
        assert_eq!(prices(vwap + most, vwap), Ok(()), "{vwap}");
        assert_eq!(prices(vwap - most, vwap), Ok(()), "{vwap}");
        assert_eq!(prices(vwap + most + 1, vwap), Err(Error::TooFarApart));
        assert_eq!(prices(vwap - most - 1, vwap), Err(Error::TooFarApart));
    }
    for (twap, vwap) in [(LARGEST_PRICE, 1), (1, LARGEST_PRICE)] {
        assert_eq!(prices(twap, vwap), Err(Error::TooFarApart));
    }
}

/// A trade of the smallest amounts can set the TWAP of a quiet ledger. This is the price it
/// gave in the tests of `sdex-prices`.
#[test]
fn refuses_what_one_tiny_trade_did_to_the_twap() {
    let (env, mut config) = setup(MAINNET);
    config.max_deviation_bps = 1_000; // the most that a contract can allow
    let consumer = deploy(&env, &config);
    let mut journal = journal(MAINNET);
    (journal.twap, journal.vwap) = (62_500_000_000_000, 25_000_000_000_000);
    assert_eq!(submit_price(&consumer, &journal), Err(Error::TooFarApart));
}

#[test]
fn refuses_a_twap_that_covers_no_time_or_too_little() {
    // The end stays where it is: 1798391843303.
    let lasting =
        |time: u64| answer(move |journal| journal.twap_start_ms = journal.twap_end_ms - time);
    assert_eq!(lasting(10_000), Ok(()));
    assert_eq!(lasting(9_999), Err(Error::TooShort));
    assert_eq!(lasting(1), Err(Error::TooShort));
    assert_eq!(lasting(0), Err(Error::NoTime));
    for start in [1_798_391_843_304, u64::MAX] {
        let backwards = answer(move |journal| journal.twap_start_ms = start);
        assert_eq!(backwards, Err(Error::NoTime));
    }
}

#[test]
fn refuses_a_twap_that_ends_in_the_future() {
    let ending = |time| answer(move |journal| journal.twap_end_ms = time);
    assert_eq!(ending(NOW * 1000), Ok(()));
    assert_eq!(ending(NOW * 1000 + 1), Err(Error::InFuture));
    assert_eq!(ending(u64::MAX), Err(Error::InFuture));
}

/// What counts is when the TWAP began. All of these end 7 seconds ago.
#[test]
fn refuses_a_twap_that_began_too_long_ago() {
    let beginning = |time| answer(move |journal| journal.twap_start_ms = time);
    let earliest = NOW * 1000 - 60_000;
    assert_eq!(beginning(earliest), Ok(()));
    assert_eq!(beginning(earliest - 1), Err(Error::TooOld));
    assert_eq!(beginning(0), Err(Error::TooOld));
}

#[test]
fn refuses_too_little_volume() {
    let volume = |volume| answer(move |journal| journal.base_volume = volume);
    assert_eq!(volume(1_000_000), Ok(()));
    assert_eq!(volume(999_999), Err(Error::VolumeTooSmall));
    assert_eq!(volume(0), Err(Error::VolumeTooSmall));
    assert_eq!(volume(u128::MAX), Ok(()));
}

#[test]
fn accepts_the_largest_numbers_where_nothing_limits_them() {
    let (consumer, mut journal) = mainnet();
    journal.trade_count = u32::MAX;
    journal.base_volume = u128::MAX;
    journal.quote_volume = u128::MAX;
    (journal.start_ledger, journal.end_ledger) = (u32::MAX, u32::MAX);
    assert_eq!(submit_price(&consumer, &journal), Ok(()));
    let price = consumer.latest().unwrap();
    assert_eq!(price.trade_count, u32::MAX);
    assert_eq!(
        (price.base_volume, price.quote_volume),
        (u128::MAX, u128::MAX)
    );
    assert_eq!(price.end_ledger, u32::MAX);
}

#[test]
fn accepts_only_newer_prices() {
    let (consumer, first) = mainnet();
    let with = |start_ledger, end_ledger| PriceJournal {
        start_ledger,
        end_ledger,
        ..first
    };
    assert_eq!(submit_price(&consumer, &first), Ok(()));
    let seal = field(PROOF, "seal");
    let other_seal = [&seal[..4], &[7; 256]].concat();
    for seal in [&seal, &other_seal] {
        assert_eq!(
            submit(&consumer, seal, &first.encode()),
            Err(Error::AlreadyAccepted)
        );
    }

    let end = first.end_ledger;
    for not_newer in [
        with(end - 1, end), // another range with the same end
        with(end - 4, end - 1),
        with(0, 0),
    ] {
        assert_eq!(submit_price(&consumer, &not_newer), Err(Error::NotNewer));
    }
    assert_eq!(consumer.latest().unwrap().end_ledger, end);

    // It may share ledgers with the one on record, if it ends later.
    let next = with(first.start_ledger, end + 1);
    assert_eq!(submit_price(&consumer, &next), Ok(()));
    assert_eq!(consumer.latest().unwrap().end_ledger, end + 1);
    // By now the first one is just an older one.
    assert_eq!(submit_price(&consumer, &first), Err(Error::NotNewer));
}

#[test]
fn a_refused_proof_does_not_block_the_right_one() {
    let (env, config) = setup(MAINNET);
    let consumer = deploy(&env, &config);
    let verifier_says = |answer: Answer| {
        env.as_contract(&config.verifier, || {
            env.storage().instance().set(&0, &answer)
        });
        submit_price(&consumer, &journal(MAINNET))
    };
    assert_eq!(
        verifier_says(Answer::UnknownError),
        Err(Error::InvalidProof)
    );
    assert_eq!(verifier_says(Answer::Nothing), Ok(()));
}
