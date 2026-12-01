use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::prelude::*;

use crate::oscillator::SineOscillator;
use crate::ports::ImpactMainThread;

pub struct ImpactAudioProcessor {
    oscillator: SineOscillator,
}

impl<'a> PluginAudioProcessor<'a, (), ImpactMainThread> for ImpactAudioProcessor {
    fn activate(
        _host: HostAudioProcessorHandle<'a>,
        _main_thread: &ImpactMainThread,
        _shared: &'a (),
        audio_config: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        Ok(Self {
            oscillator: SineOscillator::new(audio_config.sample_rate as f32),
        })
    }

    fn process(
        &mut self,
        _process: Process,
        mut audio: Audio,
        events: Events,
    ) -> Result<ProcessStatus, PluginError> {
        let mut output_port = audio
            .output_port(0)
            .ok_or(PluginError::Message("No output port found"))?;
        let mut output = output_port
            .channels()?
            .into_f32()
            .ok_or(PluginError::Message("Expected f32 output"))?;
        let buffer = output
            .channel_mut(0)
            .ok_or(PluginError::Message("Expected mono output"))?;

        buffer.fill(0.0);

        for event_batch in events.input.batch() {
            for event in event_batch.events() {
                match event.as_core_event() {
                    Some(CoreEventSpace::NoteOn(event)) if event.port_index().matches(0u16) => {
                        if let clack_plugin::events::Match::Specific(key) = event.key() {
                            self.oscillator.set_note(key);
                        }
                    }
                    Some(CoreEventSpace::NoteOff(event)) if event.port_index().matches(0u16) => {
                        self.oscillator.stop();
                    }
                    _ => {}
                }
            }

            for sample in &mut buffer[event_batch.sample_bounds()] {
                *sample = self.oscillator.next_sample();
            }
        }

        if self.oscillator.is_stopped() {
            Ok(ProcessStatus::Sleep)
        } else {
            Ok(ProcessStatus::Continue)
        }
    }
}
