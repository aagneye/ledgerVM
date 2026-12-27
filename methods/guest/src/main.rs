//! The Milestone 1 guest. It says nothing about Stellar yet: it reads the
//! canonical input and publishes the tagged SHA-256 of its payload.

use std::io::Read;

use ledger_vm_core::{parse_input, ECHO_DOMAIN};
use risc0_zkvm::{
    guest::env,
    sha::{Impl, Sha256},
};

fn main() {
    let mut input = Vec::new();
    env::stdin()
        .read_to_end(&mut input)
        .expect("cannot read the input");
    let payload = parse_input(&input).expect("input is not canonical");
    let digest = Impl::hash_bytes(&[ECHO_DOMAIN, payload].concat());
    env::commit_slice(digest.as_bytes());
}
