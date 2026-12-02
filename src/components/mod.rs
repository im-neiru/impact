//! UI components used by the Impact editor.

/// Interactive knob widgets for controlling numeric parameters.
pub mod knob;

/// Envelope visualization and draggable handles.
pub mod envelope;

pub use envelope::{EnvelopeView, ParamBinding};
pub use knob::Knob;
