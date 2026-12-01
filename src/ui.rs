use std::sync::Arc;

use nice_plug::prelude::Param;
use nice_plug_iced::{
    IcedEditor, IcedEditorState, IcedNiceContext, IcedNiceSettings, PersistentState, application,
    create_iced_editor,
    iced::{
        self, PollSubNotifier, Subscription, Theme,
        widget::{Column, column, slider, text},
    },
};

use crate::audio::ImpactParams;

struct EditorData {
    params: Arc<ImpactParams>,
}

struct ImpactGui {
    persistent_state: PersistentState<EditorData>,
    context: IcedNiceContext,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    Poll,
    OutputChanged(f32),
}

impl ImpactGui {
    fn new(persistent_state: PersistentState<EditorData>, context: IcedNiceContext) -> Self {
        Self {
            persistent_state,
            context,
        }
    }

    fn update(&mut self, message: Message) {
        if let Message::OutputChanged(value) = message {
            let param = &self.persistent_state.params.output_level;
            let setter = self.context.nice_context.param_setter();

            setter.begin_set_parameter(param);
            setter.set_parameter_normalized(param, value);
            setter.end_set_parameter(param);
        }
    }

    fn view(&self) -> Column<'_, Message> {
        let param = &self.persistent_state.params.output_level;
        let value = param.modulated_normalized_value();

        column![
            text("IMPACT").size(22),
            text("CLAP Synthesizer").size(12),
            text("Output"),
            slider(0.0..=1.0, value, Message::OutputChanged).step(0.01_f32),
            text(param.normalized_value_to_string(value, true)),
        ]
        .padding(24)
        .spacing(14)
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::poll_events().map(|_| Message::Poll)
    }

    fn theme(&self) -> Option<Theme> {
        Some(Theme::Light)
    }

    fn scale_factor(&self) -> f32 {
        self.context.user_scale_factor()
    }
}

pub(crate) fn create_editor(
    params: Arc<ImpactParams>,
    editor_state: Arc<IcedEditorState>,
    notifier: PollSubNotifier,
) -> Option<IcedEditor> {
    create_iced_editor(
        editor_state,
        EditorData { params },
        notifier,
        IcedNiceSettings::new()
            .with_tile("Impact")
            .with_always_redraw(true),
        |persistent_state, context| {
            Ok(application(
                persistent_state,
                context,
                ImpactGui::new,
                ImpactGui::update,
                ImpactGui::view,
            )
            .theme(ImpactGui::theme)
            .scale_factor(ImpactGui::scale_factor)
            .subscription(ImpactGui::subscription)
            .run())
        },
    )
}
