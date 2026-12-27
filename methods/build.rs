//! Builds the guest inside a pinned container, so every machine gets the same
//! image ID.

use std::{collections::HashMap, path::PathBuf};

use risc0_build::{embed_methods_with_options, DockerOptionsBuilder, GuestOptionsBuilder};

/// RISC Zero's guest builder image (Rust 1.97.0), pinned by digest.
const BUILDER_TAG: &str =
    "r0.1.97.0@sha256:7ae0a27fa72b10fb5c1066005bd949ae43dc4ead8a284f2d6572b99c82ab4468";

fn main() {
    // The container gets the whole repository, because the guest uses crates/.
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let docker = DockerOptionsBuilder::default()
        .root_dir(repository)
        .docker_container_tag(BUILDER_TAG)
        .build()
        .expect("docker options");
    let options = GuestOptionsBuilder::default()
        .use_docker(docker)
        .build()
        .expect("guest options");
    embed_methods_with_options(HashMap::from([("ledger-vm-guest", options)]));
}
