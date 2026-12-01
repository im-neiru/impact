mod audio;
mod oscillator;
mod ui;

use audio::ImpactPlugin;
use nice_plug::prelude::*;

nice_export_clap!(ImpactPlugin);
