mod audio;
mod components;
mod kick;
mod theme;
mod ui;

pub use audio::ImpactPlugin;
use nice_plug::prelude::*;

nice_export_clap!(ImpactPlugin);
