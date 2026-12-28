//! Cuts a range of ledgers out of an unpacked archive file, byte for byte.
//! `cut <ledger|results|transactions|scp> <first> <last> <file> <new file>`

use std::fs;

use anyhow::{bail, Result};
use stellar_archive::{ledger_of, records, Kind};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [kind, first, last, from, to] = &args[..] else {
        bail!("usage: cut <ledger|results|transactions|scp> <first> <last> <file> <new file>");
    };
    let kind = match kind.as_str() {
        "ledger" => Kind::Ledger,
        "results" => Kind::Results,
        "transactions" => Kind::Transactions,
        "scp" => Kind::Scp,
        other => bail!("unknown kind of file: {other}"),
    };
    let range = first.parse()?..=last.parse()?;

    let file = fs::read(from)?;
    let mut cut = Vec::new();
    for record in records(&file)? {
        if range.contains(&ledger_of(kind, record)?) {
            // The four bytes in front of a record are its mark.
            let start = record.as_ptr() as usize - file.as_ptr() as usize;
            cut.extend_from_slice(&file[start - 4..start + record.len()]);
        }
    }
    Ok(fs::write(to, cut)?)
}
