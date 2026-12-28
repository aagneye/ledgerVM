//! Makes real proofs. Everything here can also be done step by step, so that a run that was
//! interrupted goes on where it stopped.

use std::{fs, path::Path};

use anyhow::{anyhow, bail, ensure, Context, Result};
use ledger_vm_host::{
    check_prices, image_id, price_input, prove, prove_stark, wrap, Guest, SEGMENT_LIMIT_PO2,
};
use proof_artifact::Stark;
use serde::Serialize;
use sha2::{Digest, Sha256};

const USAGE: &str = "usage:
  ledger-vm-host
      prints the image ID of the tiny guest built on this machine
  ledger-vm-host prove <payload file> <proof.json>
      proves the tiny guest
  ledger-vm-host price-input <testnet|pubnet> <archive folder> <first> <last> <base> <quote> <input file>
      makes the price guest's input from Stellar's archive files. If the file is there
      already, it has to be the same
  ledger-vm-host prove-prices <input file> <stark.json> <proof.json>
      proves the price guest. If <stark.json> is there already, only the last step is done";

/// Decides how much memory proving needs. See `SEGMENT_LIMIT_PO2`.
const SEGMENT_SETTING: &str = "LEDGERVM_SEGMENT_PO2";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => println!("{}", image_id()),
        ["prove", payload, out] => {
            refuse_to_overwrite(out)?;
            let payload = fs::read(payload).with_context(|| format!("cannot read {payload}"))?;
            let proof = prove(&payload)?;
            write(out, &proof)?;
            println!("{}", serde_json::to_string_pretty(&proof.proving_metadata)?);
        }
        ["price-input", network, folder, first, last, base, quote, out] => {
            let ledgers = first.parse()?..=last.parse()?;
            let input = price_input(network, Path::new(folder), ledgers, base, quote)?;
            // An interrupted run goes on from its files, so they have to be about this request.
            if Path::new(out).exists() {
                ensure!(
                    fs::read(out)? == input,
                    "{out} asks for something else: use another folder"
                );
            } else {
                // Bad ledgers leave no file, which would stand in the way of good ones.
                check_prices(&input)?;
                write_whole(out, &input)?;
            }
        }
        ["prove-prices", input, stark, proof] => prove_prices(input, stark, proof)?,
        _ => bail!("{USAGE}"),
    }
    Ok(())
}

fn prove_prices(input: &str, stark_file: &str, proof_file: &str) -> Result<()> {
    refuse_to_overwrite(proof_file)?;
    let input = fs::read(input).with_context(|| format!("cannot read {input}"))?;
    // Takes seconds, and refuses bad ledgers before the expensive part.
    let (expected, cycles) = check_prices(&input)?;
    println!("the guest accepts the ledgers: {cycles} cycles");

    let stark: Stark = if Path::new(stark_file).exists() {
        println!("going on from {stark_file}");
        let file = fs::read_to_string(stark_file)?;
        serde_json::from_str(&file).map_err(|_| anyhow!("{stark_file} is damaged"))?
    } else {
        let limit = match std::env::var(SEGMENT_SETTING) {
            Ok(limit) => limit.parse().context(SEGMENT_SETTING)?,
            Err(_) => SEGMENT_LIMIT_PO2,
        };
        let stark = prove_stark(Guest::Prices, &input, limit)?;
        write(stark_file, &stark)?;
        stark
    };
    let receipt = stark
        .verify(Guest::Prices.image_id())
        .context(stark_file.to_owned())?;
    ensure!(
        receipt.journal.bytes == expected.encode(),
        "{stark_file} is a proof about something else"
    );
    // The proof does not cover this hash, so nothing else would notice.
    ensure!(
        stark.input_manifest_hash == Sha256::digest(&input)[..],
        "{stark_file} was made from another input"
    );

    let proof = wrap(Guest::Prices, &stark)?;
    ensure!(
        proof.journal == expected.encode(),
        "the proof has another journal than the run"
    );
    write(proof_file, &proof)?;
    println!("{}", serde_json::to_string_pretty(&proof.proving_metadata)?);
    Ok(())
}

fn refuse_to_overwrite(proof_file: &str) -> Result<()> {
    ensure!(
        !Path::new(proof_file).exists(),
        "{proof_file} exists, and a proof is never overwritten"
    );
    Ok(())
}

fn write(path: &str, value: &impl Serialize) -> Result<()> {
    write_whole(
        path,
        (serde_json::to_string_pretty(value)? + "\n").as_bytes(),
    )
}

/// Writes the whole file or none of it, so that an interrupted run leaves no broken one. Never
/// replaces a file, not even one that another run finished in the meantime.
fn write_whole(path: &str, bytes: &[u8]) -> Result<()> {
    let unfinished = format!("{path}.{}.unfinished", std::process::id());
    fs::write(&unfinished, bytes).with_context(|| format!("cannot write {unfinished}"))?;
    // A rename would replace the file.
    fs::hard_link(&unfinished, path)
        .with_context(|| format!("cannot write {path}, so the result is in {unfinished}"))?;
    fs::remove_file(&unfinished)?;
    println!("wrote {path}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two runs can end in the same place, hours after both looked whether it is empty.
    #[test]
    fn a_file_that_appeared_in_the_meantime_is_not_replaced() {
        let folder = std::env::temp_dir().join(format!("ledgervm-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let proof = folder.join("proof.json");
        let path = proof.to_str().unwrap();
        write_whole(path, b"first").unwrap();
        let error = format!("{:#}", write_whole(path, b"second").unwrap_err());
        assert_eq!(fs::read(&proof).unwrap(), b"first");
        // The second result is not lost either.
        let kept = error.split("the result is in ").nth(1).unwrap();
        let kept = kept.split(": ").next().unwrap();
        assert_eq!(fs::read(kept).unwrap(), b"second");
        fs::remove_dir_all(&folder).unwrap();
    }
}
