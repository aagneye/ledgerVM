//! `ledger-vm-host` prints the image ID of the guest built on this machine.
//! `ledger-vm-host prove <payload> <proof.json>` makes a real Groth16 proof.

use std::fs;

use anyhow::{bail, Context, Result};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => println!("{}", ledger_vm_host::image_id()),
        ["prove", payload, out] => {
            let payload = fs::read(payload).with_context(|| format!("cannot read {payload}"))?;
            let proof = ledger_vm_host::prove(&payload)?;
            fs::write(out, serde_json::to_string_pretty(&proof)? + "\n")?;
            println!("{}", serde_json::to_string_pretty(&proof.proving_metadata)?);
            println!("wrote {out}");
        }
        _ => bail!("usage: ledger-vm-host [prove <payload file> <proof.json>]"),
    }
    Ok(())
}
