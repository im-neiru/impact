//! **Impact** — a customizable kick synthesizer CLAP plugin.
//!
//! This crate implements [`ImpactPlugin`] using the `nice-plug` plugin
//! framework and an Iced GUI. The modules are:
//!
//! - `audio`: plugin definition, automation parameters and audio processing.
//! - `kick`: the real-time kick synthesis engine.
//! - `components`: reusable Iced widgets (knob, envelope view).
//! - `theme`: light/dark palettes and shared styling.
//! - `ui`: the editor layout and wiring to plugin parameters.
//! - `main`: a standalone binary for local testing (not part of the plugin).

mod audio;
mod components;
mod kick;
mod theme;
mod ui;

/// The plugin entry point exported to hosts via `nice_export_clap!`.
pub use audio::ImpactPlugin;
use nice_plug::prelude::*;

nice_export_clap!(ImpactPlugin);
