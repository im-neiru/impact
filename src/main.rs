//! Standalone test binary for running the plugin outside a host.
//!
//! Builds the CLAP plugin and launches it in standalone mode using
//! `nice_export_standalone`. Not part of the shipped plugin; used for local
//! testing. See `cargo run` / `cargo build --release`.

use impact::ImpactPlugin;
use nice_plug::prelude::*;

fn main() {
    nice_export_standalone::<ImpactPlugin>();
}
