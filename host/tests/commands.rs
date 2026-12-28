//! Runs the program where it must stop before it proves anything.

use std::{fs, path::PathBuf, process::Command};

const TOP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const USDC: &str = "USDC:GCZC3VUBR5SJSBTC5LNOBCL6YXEHORPVN3NWYT4MSBTJJ25VYM2X66YU";
const REAL_STARK: &str = "proofs/milestone-6/testnet-6473657-6473660/stark.json";

/// An empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Whether the program was content, and everything it printed.
fn run(args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ledger-vm-host"))
        .current_dir(TOP)
        .args(args)
        .output()
        .unwrap();
    let printed = [output.stdout, output.stderr].concat();
    (output.status.success(), String::from_utf8(printed).unwrap())
}

/// Asks for the price of XLM, from `first` to the last of the saved ledgers.
fn price_input(first: &str, out: &str) -> (bool, String) {
    let folder = "test-data/testnet";
    let request = [folder, first, "6473660", "native", USDC, out];
    run(&[&["price-input", "testnet"][..], &request].concat())
}

#[test]
fn a_folder_belongs_to_one_request() {
    let input = folder("one-request").join("input.bin");
    let out = input.to_str().unwrap();
    assert!(price_input("6473657", out).0);
    let first = fs::read(&input).unwrap();

    // An interrupted run is started again.
    assert!(price_input("6473657", out).0);

    // Going on with the old input would prove other ledgers than these.
    let (done, printed) = price_input("6473658", out);
    assert!(!done);
    assert!(printed.contains("asks for something else"), "{printed}");
    // So would a file that was cut off.
    fs::write(&input, &first[..1_000]).unwrap();
    assert!(!price_input("6473657", out).0);
    assert_eq!(fs::read(&input).unwrap(), first[..1_000]);
}

#[test]
fn bad_ledgers_leave_no_file() {
    let input = folder("no-trades").join("input.bin");
    let out = input.to_str().unwrap();
    // Nobody traded the pair in these.
    let (done, printed) = price_input("6473658", out);
    assert!(!done);
    assert!(printed.contains("NoTrades"), "{printed}");
    assert!(!input.exists());
    // So the same folder works for good ones.
    assert!(price_input("6473657", out).0);
}

#[test]
fn a_finished_proof_is_never_overwritten() {
    let folder = folder("finished");
    let proof = folder.join("proof.json");
    fs::write(&proof, "finished").unwrap();
    let out = proof.to_str().unwrap();
    for command in [
        &["prove", "proofs/milestone-2/payload.txt", out][..],
        &["prove-prices", "no-input", "no-stark.json", out],
    ] {
        let (done, printed) = run(command);
        assert!(!done);
        assert!(printed.contains("never overwritten"), "{printed}");
        assert_eq!(fs::read_to_string(&proof).unwrap(), "finished");
    }
}

/// The last step starts from a file. Each of these would give a valid proof of the wrong thing.
#[test]
fn goes_on_only_from_the_stark_proof_of_the_same_input() {
    let folder = folder("resumed");
    let name = |file: &str| folder.join(file).to_str().unwrap().to_owned();
    let (same, other) = (name("same.bin"), name("other.bin"));
    assert!(price_input("6473657", &same).0);
    // The price of USDC in XLM, from the same ledgers.
    let input = fs::read(&same).unwrap();
    let (base, quote, evidence) = (&input[..48], &input[48..96], &input[96..]);
    fs::write(&other, [quote, base, evidence].concat()).unwrap();

    let real = fs::read_to_string(PathBuf::from(TOP).join(REAL_STARK)).unwrap();
    let mut file: serde_json::Value = serde_json::from_str(&real).unwrap();
    file["input_manifest_hash"] = "00".repeat(32).into();
    let relabelled = name("relabelled.json");
    fs::write(&relabelled, file.to_string()).unwrap();
    let damaged = name("damaged.json");
    fs::write(&damaged, &real[..real.len() / 2]).unwrap();

    for (input, stark, reason) in [
        (&other, REAL_STARK, "a proof about something else"),
        (&same, &relabelled, "made from another input"),
        (&same, &damaged, "is damaged"),
    ] {
        let proof = name("proof.json");
        let (done, printed) = run(&["prove-prices", input, stark, &proof]);
        assert!(!done);
        assert!(printed.contains(reason), "{printed}");
        assert!(!PathBuf::from(proof).exists());
    }
}
