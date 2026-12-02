//! CLAP plugin definition, automation parameters and audio processing.
//!
//! [`ImpactPlugin`] is a monophonic kick instrument. Eight normalized
//! automation parameters ([`ImpactParams`]) are smoothed and passed to the
//! [`KickSynth`] every sample, enabling sample-accurate automation. The GUI
//! editor state and theme are persisted alongside the plugin.

use std::{
    num::NonZeroU32,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use nice_plug::{editor::dpi::LogicalSize, prelude::*};
use nice_plug_iced::{IcedEditor, IcedEditorState, iced::PollSubNotifier};

use crate::{kick::KickSynth, theme::ThemeMode, ui};

/// The Impact kick synthesizer plugin.
pub struct ImpactPlugin {
    params: Arc<ImpactParams>,
    kick: KickSynth,
    theme_dark: Arc<AtomicBool>,
    editor_state: Arc<IcedEditorState>,
    editor_notifier: PollSubNotifier,
}

/// Automation parameters exposed to the host.
///
/// Each field maps to a smoothed [`FloatParam`]. Values are normalized
/// `0.0..=1.0` internally; ranges, units and defaults are defined in
/// [`Default::default`].
#[derive(Params)]
pub(crate) struct ImpactParams {
    /// Pitch at note-on, in Hz.
    #[id = "start_hz"]
    pub start_hz: FloatParam,

    /// Resting pitch after the sweep, in Hz.
    #[id = "end_hz"]
    pub end_hz: FloatParam,

    /// Pitch sweep time constant, in ms.
    #[id = "pitch_decay"]
    pub pitch_decay_ms: FloatParam,

    /// Pitch sweep exponent.
    #[id = "pitch_curve"]
    pub pitch_curve: FloatParam,

    /// Amplitude time constant, in ms.
    #[id = "amp_decay"]
    pub amp_decay_ms: FloatParam,

    /// Noise level, `0..100`%.
    #[id = "noise_amount"]
    pub noise_amount: FloatParam,

    /// Noise time constant, in ms.
    #[id = "noise_decay"]
    pub noise_decay_ms: FloatParam,

    /// Output level, `0..100`%.
    #[id = "output"]
    pub output_level: FloatParam,
}

impl Default for ImpactParams {
    fn default() -> Self {
        Self {
            start_hz: FloatParam::new(
                "Start Freq",
                240.0,
                FloatRange::Skewed {
                    min: 80.0,
                    max: 600.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(5.0))
            .with_step_size(1.0)
            .with_unit(" Hz"),

            end_hz: FloatParam::new(
                "Base Freq",
                48.0,
                FloatRange::Linear {
                    min: 30.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(5.0))
            .with_step_size(1.0)
            .with_unit(" Hz"),

            pitch_decay_ms: FloatParam::new(
                "Pitch Decay",
                28.0,
                FloatRange::Skewed {
                    min: 5.0,
                    max: 150.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(5.0))
            .with_step_size(1.0)
            .with_unit(" ms"),

            pitch_curve: FloatParam::new(
                "Curve",
                1.0,
                FloatRange::Linear {
                    min: 0.25,
                    max: 3.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(5.0))
            .with_step_size(0.05),

            amp_decay_ms: FloatParam::new(
                "Amp Decay",
                280.0,
                FloatRange::Skewed {
                    min: 40.0,
                    max: 1000.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(5.0))
            .with_step_size(1.0)
            .with_unit(" ms"),

            noise_amount: FloatParam::new(
                "Noise",
                12.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(5.0))
            .with_step_size(1.0)
            .with_unit("%"),

            noise_decay_ms: FloatParam::new(
                "Noise Decay",
                12.0,
                FloatRange::Skewed {
                    min: 3.0,
                    max: 60.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(5.0))
            .with_step_size(1.0)
            .with_unit(" ms"),

            output_level: FloatParam::new(
                "Output",
                75.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(5.0))
            .with_step_size(1.0)
            .with_unit("%"),
        }
    }
}

impl Default for ImpactPlugin {
    fn default() -> Self {
        Self {
            params: Arc::new(ImpactParams::default()),
            kick: KickSynth::new(1.0),
            theme_dark: Arc::new(AtomicBool::new(false)),
            editor_state: IcedEditorState::from_size(LogicalSize::new(660.0, 500.0), 1.0),
            editor_notifier: PollSubNotifier::new(),
        }
    }
}

impl Plugin for ImpactPlugin {
    const NAME: &'static str = "Impact";
    const VENDOR: &'static str = "im-neiru";
    const URL: &'static str = "https://github.com/im-neiru/impact";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(1),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type Editor = IcedEditor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        ui::create_editor(
            Arc::clone(&self.params),
            Arc::clone(&self.theme_dark),
            Arc::clone(&self.editor_state),
            self.editor_notifier.clone(),
        )
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.kick.set_sample_rate(buffer_config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.kick.stop();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let mut next_event = context.next_event();

        for (sample_id, channel_samples) in buffer.iter_samples().enumerate() {
            while let Some(event) = next_event {
                if event.timing() > sample_id as u32 {
                    break;
                }

                if let NoteEvent::NoteOn { velocity, .. } = event {
                    self.kick.trigger(velocity);
                }

                next_event = context.next_event();
            }

            let start_hz = self.params.start_hz.smoothed.next();
            let end_hz = self.params.end_hz.smoothed.next();
            let pitch_decay_ms = self.params.pitch_decay_ms.smoothed.next();
            let pitch_curve = self.params.pitch_curve.smoothed.next();
            let amp_decay_ms = self.params.amp_decay_ms.smoothed.next();
            let noise_amount = self.params.noise_amount.smoothed.next() / 100.0;
            let noise_decay_ms = self.params.noise_decay_ms.smoothed.next();
            let level = self.params.output_level.smoothed.next() / 100.0;

            let sample = self.kick.next_sample(
                start_hz,
                end_hz,
                pitch_decay_ms,
                pitch_curve,
                amp_decay_ms,
                noise_amount,
                noise_decay_ms,
            ) * level;

            for channel_sample in channel_samples {
                *channel_sample = sample;
            }
        }

        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for ImpactPlugin {
    const CLAP_ID: &'static str = "com.im-neiru.impact";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Customizable kick synthesizer");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Drum,
        ClapFeature::Mono,
    ];
}

/// Read the persisted theme flag as a [`ThemeMode`]. `true` → dark.
pub(crate) fn load_theme_mode(flag: &AtomicBool) -> ThemeMode {
    if flag.load(Ordering::Relaxed) {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    }
}

/// Store `mode` in `flag`. Sets `true` for dark, `false` for light.
pub(crate) fn store_theme_mode(flag: &AtomicBool, mode: ThemeMode) {
    flag.store(matches!(mode, ThemeMode::Dark), Ordering::Relaxed);
}
