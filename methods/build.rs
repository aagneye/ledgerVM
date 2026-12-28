//! Builds the guests inside a pinned container, so every machine gets the same
//! image IDs.

use std::{collections::HashMap, env, path::PathBuf};

use risc0_build::{embed_methods_with_options, DockerOptionsBuilder, GuestOptionsBuilder};

/// RISC Zero's guest builder image (Rust 1.97.0), pinned by digest.
const BUILDER_TAG: &str =
    "r0.1.97.0@sha256:7ae0a27fa72b10fb5c1066005bd949ae43dc4ead8a284f2d6572b99c82ab4468";

fn main() {
    // The container gets the whole repository, because the guests use crates/.
    // Asked for at run time: two checkouts can share one target folder, and then
    // this program may have been compiled in the other one.
    let methods = env::var_os("CARGO_MANIFEST_DIR").expect("set by Cargo");
    let repository = PathBuf::from(methods).join("..");
    let docker = DockerOptionsBuilder::default()
        .root_dir(repository)
        .docker_container_tag(BUILDER_TAG)
        .build()
        .expect("docker options");
    let options = GuestOptionsBuilder::default()
        .use_docker(docker)
        .build()
        .expect("guest options");
    embed_methods_with_options(HashMap::from([
        ("ledger-vm-guest", options.clone()),
        ("stellar-guest", options.clone()),
        ("price-guest", options),
    ]));
}
