use std::{num::NonZeroU32, sync::Arc};

use nice_plug::{editor::dpi::LogicalSize, prelude::*};
use nice_plug_iced::{IcedEditor, IcedEditorState, iced::PollSubNotifier};

use crate::{oscillator::SineOscillator, ui};

pub struct ImpactPlugin {
    params: Arc<ImpactParams>,
    oscillator: SineOscillator,
    active_note: Option<u8>,
    editor_state: Arc<IcedEditorState>,
    editor_notifier: PollSubNotifier,
}

#[derive(Params)]
pub(crate) struct ImpactParams {
    #[id = "output"]
    pub output_level: FloatParam,
}

impl Default for ImpactParams {
    fn default() -> Self {
        Self {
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
            oscillator: SineOscillator::new(1.0),
            active_note: None,
            editor_state: IcedEditorState::from_size(LogicalSize::new(520.0, 340.0), 1.0),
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
        self.oscillator.set_sample_rate(buffer_config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.active_note = None;
        self.oscillator.stop();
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

                match event {
                    NoteEvent::NoteOn { key, .. } => {
                        let key = key.number_or_middle_c();
                        self.active_note = Some(key);
                        self.oscillator.set_note(u16::from(key));
                    }
                    NoteEvent::NoteOff { key, .. }
                        if self.active_note == Some(key.number_or_middle_c()) =>
                    {
                        self.active_note = None;
                        self.oscillator.stop();
                    }
                    _ => {}
                }

                next_event = context.next_event();
            }

            let level = self.params.output_level.smoothed.next() / 100.0;
            let sample = self.oscillator.next_sample() * level;

            for channel_sample in channel_samples {
                *channel_sample = sample;
            }
        }

        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for ImpactPlugin {
    const CLAP_ID: &'static str = "com.im-neiru.impact";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A simple monophonic sine synthesizer");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Drum,
        ClapFeature::Mono,
    ];
}
