mod audio;
mod oscillator;
mod ports;

use audio::ImpactAudioProcessor;
use clack_extensions::{audio_ports::PluginAudioPorts, note_ports::PluginNotePorts};
use clack_plugin::prelude::*;
use ports::ImpactMainThread;

pub struct ImpactPlugin;

impl Plugin for ImpactPlugin {
    type AudioProcessor<'a> = ImpactAudioProcessor;
    type Shared<'a> = ();
    type MainThread<'a> = ImpactMainThread;

    fn declare_extensions(
        builder: &mut PluginExtensions<Self>,
        _shared: Option<&Self::Shared<'_>>,
    ) {
        builder
            .register::<PluginAudioPorts>()
            .register::<PluginNotePorts>();
    }
}

impl DefaultPluginFactory for ImpactPlugin {
    fn get_descriptor() -> PluginDescriptor {
        use clack_plugin::plugin::features::*;

        PluginDescriptor::new("com.im-neiru.impact", "Impact").with_features([
            INSTRUMENT,
            SYNTHESIZER,
            MONO,
        ])
    }

    fn new_shared(_host: HostSharedHandle<'_>) -> Result<Self::Shared<'_>, PluginError> {
        Ok(())
    }

    fn new_main_thread<'a>(
        _host: HostMainThreadHandle<'a>,
        _shared: &'a Self::Shared<'a>,
    ) -> Result<Self::MainThread<'a>, PluginError> {
        Ok(ImpactMainThread)
    }
}

clack_export_entry!(SinglePluginEntry<ImpactPlugin>);
