//! Submits real proofs to both contracts, and everything that must be refused.

use consumer_twap::{Accepted, ConsumerTwap, ConsumerTwapClient, Error};
use groth16_verifier::{RiscZeroGroth16Verifier, RiscZeroGroth16VerifierClient};
use risc0_interface::{Receipt, ReceiptClaim, VerifierError};
use soroban_sdk::{
    contract, contractimpl, contracttype,
    crypto::bn254::Fr,
    map, symbol_short,
    testutils::{Address as _, Events, Ledger},
    vec, Address, Bytes, BytesN, Env, Event, IntoVal, InvokeError, Symbol, Val,
};

/// Two proofs of the same run. Groth16 proofs contain random numbers, so they differ.
const PROOF: &str = include_str!("../../../proofs/milestone-2/proof.json");
const SECOND_PROOF: &str = include_str!("../../../proofs/milestone-2/second-proof.json");

/// A real proof made by RISC Zero 3.0.0, from the tests of Nethermind's verifier.
const OLD_SEAL: &str = "\
    73c457ba00ed80ebea52a2d76cdb53fd339768be101bbf733414e516a89b62d6466d8fa827a3d9d7759b77bd\
    ac2eda08a4248aa32f42b93384ba7844ddad105b539aecf0108793c7cd9347d4b34ae3c5e3944fff50743f3c\
    aaae49219bbeb2d3286856850a05600f8fc387adcd0db957678a00737370a11381fe92d8c699328bc868b50f\
    26ef6c70fc43b0dd8365a72c0bc987d812802192271c248cecf90d463a2f6f93181af897801e059429acfc21\
    f522a53c6185806f69f117b86dbf5628bbc64975026d1c849506f3077964d07c1accd5893d21535d28a4de56\
    23ee63b110a8f1d20839f88f4f6956f8389d295ac04e706687d9cc381639a8e639211e9b4680311b";
const OLD_IMAGE_ID: &str = "a77e54910c792ddc3f14878f3f1360af96612408d69074e87389a215f57595b9";
const OLD_JOURNAL: &str = "01000078";

/// ALLOWED_CONTROL_ROOT and BN254_IDENTITY_CONTROL_ID, as RISC Zero 3.2.0's source has them
/// in risc0/circuit/recursion/src/control_id.rs.
const CONTROL_ROOT: &str = "361e9e5b78c94f38bce5bb51b4c8c0464ade2e6b1a57500bb857a33443d0d775";
const CONTROL_ID: &str = "1b90cf3d85c89ffd1c5f66fa9749337ac1993615888ba7f92b0cb59a01369706";

fn bytes(hex: &str) -> Vec<u8> {
    hex::decode(hex.trim()).unwrap()
}

fn field(proof: &str, name: &str) -> Vec<u8> {
    let proof: serde_json::Value = serde_json::from_str(proof).unwrap();
    bytes(proof[name].as_str().unwrap())
}

/// The image ID as the guest's build wrote it.
fn image_id() -> Vec<u8> {
    bytes(include_str!("../../../methods/IMAGE_ID"))
}

fn deploy(image_id: &[u8]) -> ConsumerTwapClient<'static> {
    let env = Env::default();
    let verifier = env.register(RiscZeroGroth16Verifier, ());
    deploy_with(&env, &verifier, image_id)
}

fn deploy_with(env: &Env, verifier: &Address, image_id: &[u8]) -> ConsumerTwapClient<'static> {
    let image_id: BytesN<32> = Bytes::from_slice(env, image_id).try_into().unwrap();
    let consumer = env.register(ConsumerTwap, (verifier, image_id));
    ConsumerTwapClient::new(env, &consumer)
}

fn submit(consumer: &ConsumerTwapClient, seal: &[u8], journal: &[u8]) -> Result<(), Error> {
    let seal = Bytes::from_slice(&consumer.env, seal);
    let journal = Bytes::from_slice(&consumer.env, journal);
    consumer
        .try_submit(&seal, &journal)
        .map(|accepted| accepted.unwrap())
        .map_err(|refused| refused.expect("the contract stopped without giving a reason"))
}

fn accepted_at(consumer: &ConsumerTwapClient, journal: &[u8]) -> Option<u32> {
    consumer.accepted_at(&Bytes::from_slice(&consumer.env, journal))
}

/// Checks that the contract published this journal, and worked out the digest that comes
/// with it.
fn assert_published(consumer: &ConsumerTwapClient, example: &str) {
    let env = &consumer.env;
    let digest: [u8; 32] = field(example, "journal_digest").try_into().unwrap();
    let event = Accepted {
        journal_digest: BytesN::from_array(env, &digest),
        journal: Bytes::from_slice(env, &field(example, "journal")),
    };
    assert_eq!(env.events().all(), [event.to_xdr(env, &consumer.address)]);
}

#[test]
fn accepts_the_real_proof_and_records_it() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let consumer = deploy(&image_id());
    let env = &consumer.env;
    env.ledger().set_sequence_number(1234);
    assert_eq!(accepted_at(&consumer, &journal), None);

    assert_eq!(submit(&consumer, &seal, &journal), Ok(()));

    // The digest the contract worked out is the one the prover's Rust code did.
    assert_published(&consumer, PROOF);
    assert_eq!(accepted_at(&consumer, &journal), Some(1234));
}

#[test]
fn refuses_seals_for_other_verifiers() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let consumer = deploy(&image_id());
    for selector in [
        [0xe7, 0x1e, 0x66, 0x20], // RISC Zero 3.1.0, whose proofs can be forged
        [0x73, 0xc4, 0x57, 0xba], // RISC Zero 3.0.0
        [0xff, 0xff, 0xff, 0xff], // RISC Zero's development mode, which proves nothing
    ] {
        let seal = [&selector, &seal[4..]].concat();
        assert_eq!(
            submit(&consumer, &seal, &journal),
            Err(Error::WrongSelector)
        );
    }
}

#[test]
fn refuses_a_proof_made_by_an_older_release() {
    // The contract expects the very program that was proved, so only the release is wrong.
    let consumer = deploy(&bytes(OLD_IMAGE_ID));
    let (seal, journal) = (bytes(OLD_SEAL), bytes(OLD_JOURNAL));
    assert_eq!(
        submit(&consumer, &seal, &journal),
        Err(Error::WrongSelector)
    );
    let relabelled = [&field(PROOF, "seal")[..4], &seal[4..]].concat();
    assert_eq!(
        submit(&consumer, &relabelled, &journal),
        Err(Error::InvalidProof)
    );
}

#[test]
fn refuses_a_proof_with_any_byte_changed() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let consumer = deploy(&image_id());
    for i in 4..seal.len() {
        let mut changed = seal.clone();
        changed[i] ^= 1;
        assert_eq!(
            submit(&consumer, &changed, &journal),
            Err(Error::InvalidProof),
            "byte {i}"
        );
    }
}

#[test]
fn refuses_seals_of_the_wrong_length() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let consumer = deploy(&image_id());
    for short in [0, 3] {
        assert_eq!(
            submit(&consumer, &seal[..short], &journal),
            Err(Error::WrongSelector)
        );
    }
    let long = [&seal[..], &[0]].concat();
    for wrong in [&seal[..4], &seal[..259], &long] {
        assert_eq!(submit(&consumer, wrong, &journal), Err(Error::InvalidProof));
    }
}

#[test]
fn refuses_another_journal() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let consumer = deploy(&image_id());
    let mut changed = journal.clone();
    changed[31] ^= 1;
    let long = [&journal[..], &[0]].concat();
    for wrong in [&changed[..], &long, &[]] {
        assert_eq!(submit(&consumer, &seal, wrong), Err(Error::InvalidProof));
        assert_eq!(accepted_at(&consumer, wrong), None);
    }
}

#[test]
fn refuses_a_proof_of_another_program() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let reversed: Vec<u8> = image_id().into_iter().rev().collect();
    // RISC Zero holds an image ID as eight little-endian words.
    let swapped: Vec<u8> = image_id()
        .chunks(4)
        .flat_map(|word| word.iter().rev().copied())
        .collect();
    for other in [reversed, swapped] {
        assert_eq!(
            submit(&deploy(&other), &seal, &journal),
            Err(Error::InvalidProof)
        );
    }
}

/// Stands in for the verifier, and gives the answer it was created with.
#[contract]
struct StandIn;

#[contracttype]
#[derive(Clone, Copy, Debug)]
enum Answer {
    Nothing,
    False,
    True,
    UnknownError,
    Stop,
}

#[contractimpl]
impl StandIn {
    pub fn __constructor(env: Env, answer: Answer) {
        env.storage().instance().set(&0, &answer);
    }

    pub fn verify(env: Env, _seal: Bytes, _image_id: BytesN<32>, _journal: BytesN<32>) -> Val {
        match env.storage().instance().get(&0).unwrap() {
            Answer::Nothing => ().into_val(&env),
            Answer::False => false.into_val(&env),
            Answer::True => true.into_val(&env),
            Answer::UnknownError => soroban_sdk::Error::from_contract_error(99).into_val(&env),
            Answer::Stop => panic!("stopped"),
        }
    }
}

/// Nethermind's issue #22 is about callers that drop the verifier's answer.
#[test]
fn records_only_when_the_verifier_says_a_plain_yes() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let env = Env::default();
    let ask = |verifier: &Address| {
        let consumer = deploy_with(&env, verifier, &image_id());
        let answer = submit(&consumer, &seal, &journal);
        assert_eq!(accepted_at(&consumer, &journal).is_some(), answer.is_ok());
        answer
    };
    // The verifier says yes by returning nothing.
    assert_eq!(ask(&env.register(StandIn, (Answer::Nothing,))), Ok(()));
    for answer in [
        Answer::False,
        Answer::True,
        Answer::UnknownError,
        Answer::Stop,
    ] {
        let verifier = env.register(StandIn, (answer,));
        assert_eq!(ask(&verifier), Err(Error::InvalidProof), "{answer:?}");
    }
    let no_contract = Address::generate(&env);
    assert_eq!(ask(&no_contract), Err(Error::InvalidProof));
}

/// The journals that `ledger-vm-core` is tested with. There is no proof of one yet, so a
/// stand-in for the verifier says yes. The contract does not read them, it hashes them.
#[test]
fn gives_a_stellar_journal_the_documented_digest() {
    for example in [
        include_str!("../../../test-data/testnet/journal.json"),
        include_str!("../../../test-data/pubnet/journal.json"),
    ] {
        let env = Env::default();
        let verifier = env.register(StandIn, (Answer::Nothing,));
        let consumer = deploy_with(&env, &verifier, &image_id());
        let (seal, journal) = (field(PROOF, "seal"), field(example, "journal"));
        assert_eq!(submit(&consumer, &seal, &journal), Ok(()));
        assert_published(&consumer, example);
    }
}

#[test]
fn a_refused_proof_does_not_block_the_right_one() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let consumer = deploy(&image_id());
    let mut changed = seal.clone();
    changed[100] ^= 1;
    assert_eq!(
        submit(&consumer, &changed, &journal),
        Err(Error::InvalidProof)
    );
    assert_eq!(accepted_at(&consumer, &journal), None);
    assert_eq!(submit(&consumer, &seal, &journal), Ok(()));
}

#[test]
fn accepts_a_journal_once() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let second = field(SECOND_PROOF, "seal");
    assert_ne!(seal, second);
    assert_eq!(submit(&deploy(&image_id()), &second, &journal), Ok(()));

    let consumer = deploy(&image_id());
    assert_eq!(submit(&consumer, &seal, &journal), Ok(()));
    for replay in [&seal, &second] {
        assert_eq!(
            submit(&consumer, replay, &journal),
            Err(Error::AlreadyAccepted)
        );
    }
    // Long after the record's lifetime has run out, it still blocks a replay.
    let env = &consumer.env;
    env.ledger().with_mut(|ledger| {
        ledger.sequence_number += 2 * ledger.max_entry_ttl;
    });
    assert_eq!(
        submit(&consumer, &seal, &journal),
        Err(Error::AlreadyAccepted)
    );
}

/// scripts/testnet-demo.sh works out the same name.
#[test]
fn a_record_is_named_after_the_program_and_the_journal() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let consumer = deploy(&image_id());
    let env = &consumer.env;
    let both = Bytes::from_slice(env, &[image_id(), journal.clone()].concat());
    let name = (
        Symbol::new(env, "Accepted"),
        env.crypto().sha256(&both).to_bytes(),
    );
    let on_record = || env.as_contract(&consumer.address, || env.storage().persistent().has(&name));
    assert!(!on_record());
    assert_eq!(submit(&consumer, &seal, &journal), Ok(()));
    assert!(on_record());
}

#[test]
fn a_record_can_be_read_for_30_days_without_restoring_it() {
    let (seal, journal) = (field(PROOF, "seal"), field(PROOF, "journal"));
    let consumer = deploy(&image_id());
    let env = &consumer.env;
    assert_eq!(submit(&consumer, &seal, &journal), Ok(()));
    let accepted = env.ledger().sequence();
    let restored_after = |ledgers: u32| {
        env.ledger().set_sequence_number(accepted + ledgers);
        // The first read restores the contract itself, if it has been archived.
        assert_eq!(accepted_at(&consumer, &[]), None);
        assert_eq!(accepted_at(&consumer, &journal), Some(accepted));
        env.cost_estimate().resources().disk_read_entries
    };
    let month = 30 * 24 * 60 * 60 / 5;
    assert_eq!(restored_after(month), 0);
    assert_eq!(restored_after(month + 1), 1);
}

#[test]
fn the_constructor_runs_once() {
    let consumer = deploy(&image_id());
    let env = &consumer.env;
    let (verifier, program) = (consumer.verifier(), consumer.image_id());
    assert_eq!(program.to_array()[..], image_id()[..]);

    // No other function sets them.
    let args = (consumer.address.clone(), BytesN::from_array(env, &[7; 32])).into_val(env);
    let constructor = Symbol::new(env, "__constructor");
    let again = env.try_invoke_contract::<(), InvokeError>(&consumer.address, &constructor, args);
    assert!(again.is_err());
    assert_eq!(
        (consumer.verifier(), consumer.image_id()),
        (verifier, program)
    );
}

/// Why the consumer must handle two kinds of failure.
#[test]
fn the_verifier_returns_an_error_or_stops() {
    let env = Env::default();
    let verifier = env.register(RiscZeroGroth16Verifier, ());
    let verifier = RiscZeroGroth16VerifierClient::new(&env, &verifier);
    let seal = field(PROOF, "seal");
    let image_id: BytesN<32> = Bytes::from_slice(&env, &image_id()).try_into().unwrap();
    let digest: [u8; 32] = field(PROOF, "journal_digest").try_into().unwrap();
    let digest = BytesN::from_array(&env, &digest);
    let verify =
        |seal: &[u8]| verifier.try_verify(&Bytes::from_slice(&env, seal), &image_id, &digest);
    assert_eq!(verify(&seal), Ok(Ok(())));

    // Points on the curve, but the first and the last are swapped: a returned error.
    let swapped = [&seal[..4], &seal[196..], &seal[68..196], &seal[4..68]].concat();
    assert_eq!(verify(&swapped), Err(Ok(VerifierError::InvalidProof)));

    // Not a point on the curve: the host stops the verifier.
    let mut changed = seal.clone();
    changed[67] ^= 1;
    assert!(matches!(verify(&changed), Err(Err(_))));
}

fn reversed(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().rev().copied().collect()
}

fn bytes32(env: &Env, bytes: &[u8]) -> BytesN<32> {
    Bytes::from_slice(env, bytes).try_into().unwrap()
}

/// Calls the verifier's `verify_proof`, which checks a proof against five numbers.
fn verify_proof(
    verifier: &RiscZeroGroth16VerifierClient,
    seal: &[u8],
    claim: &BytesN<32>,
    control_id: &[u8],
) -> Result<bool, Result<VerifierError, InvokeError>> {
    let env = &verifier.env;
    let point = |bytes: &[u8]| Bytes::from_slice(env, bytes).to_val();
    let proof = map![
        env,
        (symbol_short!("a"), point(&seal[4..68])),
        (symbol_short!("b"), point(&seal[68..196])),
        (symbol_short!("c"), point(&seal[196..])),
    ];
    // RISC Zero splits a digest into two numbers, read from its last byte to its first.
    let halves = |digest: &[u8]| {
        let digest = reversed(digest);
        [&digest[16..], &digest[..16]].map(|half| [&[0; 16], half].concat())
    };
    let [root_0, root_1] = halves(&bytes(CONTROL_ROOT));
    let [claim_0, claim_1] = halves(&claim.to_array());
    let mut numbers = vec![env];
    for number in [&root_0, &root_1, &claim_0, &claim_1, control_id] {
        numbers.push_back(Fr::from_bytes(bytes32(env, number)));
    }
    let args = (proof, numbers).into_val(env);
    env.try_invoke_contract(&verifier.address, &Symbol::new(env, "verify_proof"), args)
        .map(|answer| answer.unwrap())
}

/// Both orders of the control ID are valid numbers, so only a real proof shows which is right.
#[test]
fn a_proof_needs_the_control_id_read_from_its_last_byte() {
    let env = Env::default();
    let verifier = env.register(RiscZeroGroth16Verifier, ());
    let verifier = RiscZeroGroth16VerifierClient::new(&env, &verifier);
    let program = bytes32(&env, &image_id());
    let digest = bytes32(&env, &field(PROOF, "journal_digest"));
    let claim = ReceiptClaim::new(&env, program, digest).digest(&env);
    let as_written = bytes(CONTROL_ID);
    let ask =
        |control_id: &[u8]| verify_proof(&verifier, &field(PROOF, "seal"), &claim, control_id);
    assert_eq!(ask(&reversed(&as_written)), Ok(true));
    assert_eq!(ask(&as_written), Ok(false));

    let settings = include_str!("../../groth16-verifier/parameters.json");
    let settings: serde_json::Value = serde_json::from_str(settings).unwrap();
    let ours = settings["bn254_control_id"].as_str().unwrap();
    assert_eq!(bytes(ours), reversed(&as_written));
}

/// The verifier can be asked in three ways. To a wrong proof `verify_proof` answers `false`,
/// not an error, so a caller has to read that answer.
#[test]
fn no_way_to_ask_the_verifier_accepts_a_fake() {
    let env = Env::default();
    let verifier = env.register(RiscZeroGroth16Verifier, ());
    let verifier = RiscZeroGroth16VerifierClient::new(&env, &verifier);
    let control_id = reversed(&bytes(CONTROL_ID));
    let accepted = |seal: &[u8], program: &[u8], digest: &[u8]| {
        let (program, digest) = (bytes32(&env, program), bytes32(&env, digest));
        let claim = ReceiptClaim::new(&env, program.clone(), digest.clone()).digest(&env);
        let receipt = Receipt {
            seal: Bytes::from_slice(&env, seal),
            claim_digest: claim.clone(),
        };
        [
            verifier.try_verify(&receipt.seal, &program, &digest) == Ok(Ok(())),
            verifier.try_verify_integrity(&receipt) == Ok(Ok(())),
            verify_proof(&verifier, seal, &claim, &control_id) == Ok(true),
        ]
    };

    let (seal, digest) = (field(PROOF, "seal"), field(PROOF, "journal_digest"));
    let program = image_id();
    assert_eq!(accepted(&seal, &program, &digest), [true; 3]);

    let mut off_the_curve = seal.clone();
    off_the_curve[67] ^= 1;
    let swapped = [&seal[..4], &seal[196..], &seal[68..196], &seal[4..68]].concat();
    let zeros = [&seal[..4], &[0; 256]].concat();
    for fake in [&off_the_curve, &swapped, &zeros] {
        assert_eq!(accepted(fake, &program, &digest), [false; 3]);
    }
    assert_eq!(accepted(&seal, &reversed(&program), &digest), [false; 3]);
    assert_eq!(accepted(&seal, &program, &reversed(&digest)), [false; 3]);
}
