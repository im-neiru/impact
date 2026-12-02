//! Iced editor construction and layout.
//!
//! [`create_editor`] builds the plugin's GUI, wires controls to plugin
//! parameters, and keeps the selected light/dark theme in sync with shared
//! state. Layout is fully responsive: all cards fill the available space and
//! knobs are evenly distributed.

use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use iconflow::{Pack, Size, Style, fonts, try_icon};
use nice_plug::prelude::{FloatParam, Param};
use nice_plug_iced::{
    IcedEditor, IcedEditorState, IcedNiceContext, IcedNiceSettings, PersistentState, application,
    create_iced_editor,
    iced::{
        self, Alignment, Background, Border, Color, Element, Font, Length, PollSubNotifier,
        Subscription, Theme,
        widget::{Space, button, column, container, row, text},
    },
};

use crate::{
    audio::{ImpactParams, load_theme_mode, store_theme_mode},
    components::{EnvelopeView, Knob, ParamBinding},
    theme::{Palette, ThemeMode},
};

struct EditorData {
    params: Arc<ImpactParams>,
    theme_dark: Arc<AtomicBool>,
}

struct ImpactGui {
    persistent_state: PersistentState<EditorData>,
    context: IcedNiceContext,
    theme_mode: ThemeMode,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    Poll,
    StartHzChanged(f32),
    EndHzChanged(f32),
    PitchDecayChanged(f32),
    PitchCurveChanged(f32),
    AmpDecayChanged(f32),
    NoiseAmountChanged(f32),
    NoiseDecayChanged(f32),
    OutputChanged(f32),
    ToggleTheme,
}

impl ImpactGui {
    fn new(persistent_state: PersistentState<EditorData>, context: IcedNiceContext) -> Self {
        let theme_mode = load_theme_mode(&persistent_state.theme_dark);
        Self {
            persistent_state,
            context,
            theme_mode,
        }
    }

    fn set_param(&self, param: &FloatParam, normalized: f32) {
        let setter = self.context.nice_context.param_setter();
        setter.begin_set_parameter(param);
        setter.set_parameter_normalized(param, normalized);
        setter.end_set_parameter(param);
    }

    fn update(&mut self, message: Message) {
        let params = &self.persistent_state.params;
        match message {
            Message::Poll => {}
            Message::StartHzChanged(v) => self.set_param(&params.start_hz, v),
            Message::EndHzChanged(v) => self.set_param(&params.end_hz, v),
            Message::PitchDecayChanged(v) => self.set_param(&params.pitch_decay_ms, v),
            Message::PitchCurveChanged(v) => self.set_param(&params.pitch_curve, v),
            Message::AmpDecayChanged(v) => self.set_param(&params.amp_decay_ms, v),
            Message::NoiseAmountChanged(v) => self.set_param(&params.noise_amount, v),
            Message::NoiseDecayChanged(v) => self.set_param(&params.noise_decay_ms, v),
            Message::OutputChanged(v) => self.set_param(&params.output_level, v),
            Message::ToggleTheme => {
                self.theme_mode = self.theme_mode.toggled();
                store_theme_mode(&self.persistent_state.theme_dark, self.theme_mode);
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let palette = Palette::from_mode(self.theme_mode);
        let params = &self.persistent_state.params;

        let (icon_name, icon_style) = if self.theme_mode.is_dark() {
            ("moon", Style::Regular)
        } else {
            ("sun", Style::Regular)
        };
        let icon = try_icon(Pack::Phosphor, icon_name, icon_style, Size::Regular).ok();
        let icon_glyph = icon
            .map(|icon| char::from_u32(icon.codepoint).unwrap_or('?'))
            .unwrap_or('?');
        let icon_family = icon.map(|icon| icon.family).unwrap_or("Phosphor Regular");

        let theme_toggle = button(
            row![
                text(icon_glyph.to_string())
                    .size(16)
                    .font(Font::with_name(icon_family))
                    .color(palette.text_primary),
                text(self.theme_mode.label())
                    .size(11)
                    .color(palette.text_primary),
            ]
            .align_y(Alignment::Center)
            .spacing(6),
        )
        .padding([6, 14])
        .style(move |_, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => palette.accent_soft,
                _ => palette.surface,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: palette.text_primary,
                border: Border {
                    color: palette.border,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            }
        })
        .on_press(Message::ToggleTheme);

        let header = row![
            column![
                text("IMPACT").size(22).color(palette.text_primary),
                text("  by im-neiru").size(12).color(palette.text_muted),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            theme_toggle,
        ]
        .align_y(Alignment::Center)
        .spacing(12)
        .width(Length::Fill);

        let envelope_card = container(
            column![
                row![
                    text("ENVELOPE").size(11).color(palette.text_muted),
                    Space::new().width(Length::Fill),
                ]
                .width(Length::Fill),
                EnvelopeView {
                    start_hz: params.start_hz.value(),
                    end_hz: params.end_hz.value(),
                    pitch_decay_ms: params.pitch_decay_ms.value(),
                    pitch_curve: params.pitch_curve.value(),
                    amp_decay_ms: params.amp_decay_ms.value(),
                    noise_amount: params.noise_amount.value() / 100.0,
                    noise_decay_ms: params.noise_decay_ms.value(),
                    palette,
                    amp_decay: param_binding(&params.amp_decay_ms, Message::AmpDecayChanged),
                    pitch_decay: param_binding(&params.pitch_decay_ms, Message::PitchDecayChanged),
                    noise_level: param_binding(&params.noise_amount, Message::NoiseAmountChanged),
                    noise_time: param_binding(&params.noise_decay_ms, Message::NoiseDecayChanged),
                }
                .view(),
            ]
            .spacing(8)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14)
        .style(move |_| palette.card_style());

        let pitch_card = container(
            column![
                text("PITCH").size(11).color(palette.text_muted),
                row![
                    knob_cell(param_knob(
                        "Start",
                        &params.start_hz,
                        palette,
                        Message::StartHzChanged,
                        palette.accent
                    )),
                    knob_cell(param_knob(
                        "Base",
                        &params.end_hz,
                        palette,
                        Message::EndHzChanged,
                        palette.accent_alt
                    )),
                    knob_cell(param_knob(
                        "Decay",
                        &params.pitch_decay_ms,
                        palette,
                        Message::PitchDecayChanged,
                        palette.accent_secondary
                    )),
                    knob_cell(param_knob(
                        "Curve",
                        &params.pitch_curve,
                        palette,
                        Message::PitchCurveChanged,
                        palette.accent_alt
                    )),
                ]
                .spacing(8)
                .width(Length::Fill),
            ]
            .spacing(10)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding(14)
        .style(move |_| palette.card_style());

        let body_card = container(
            column![
                text("NOISE & OUTPUT").size(11).color(palette.text_muted),
                row![
                    knob_cell(param_knob(
                        "Amp",
                        &params.amp_decay_ms,
                        palette,
                        Message::AmpDecayChanged,
                        palette.accent_secondary
                    )),
                    knob_cell(param_knob(
                        "Noise",
                        &params.noise_amount,
                        palette,
                        Message::NoiseAmountChanged,
                        palette.accent_alt
                    )),
                    knob_cell(param_knob(
                        "N-Decay",
                        &params.noise_decay_ms,
                        palette,
                        Message::NoiseDecayChanged,
                        palette.accent_secondary
                    )),
                    knob_cell(param_knob(
                        "Output",
                        &params.output_level,
                        palette,
                        Message::OutputChanged,
                        palette.accent_alt
                    )),
                ]
                .spacing(8)
                .width(Length::Fill),
            ]
            .spacing(10)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding(14)
        .style(move |_| palette.card_style());

        let controls_row = row![pitch_card, body_card]
            .spacing(12)
            .width(Length::Fill)
            .align_y(Alignment::Start);

        let root = column![header, envelope_card, controls_row]
            .spacing(12)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill);

        container(root)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(palette.canvas)),
                ..Default::default()
            })
            .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::poll_events().map(|_| Message::Poll)
    }

    fn theme(&self) -> Option<Theme> {
        Some(self.theme_mode.iced_theme())
    }

    fn scale_factor(&self) -> f32 {
        self.context.user_scale_factor()
    }
}

fn param_binding<'a>(
    param: &FloatParam,
    on_change: impl Fn(f32) -> Message + 'a,
) -> ParamBinding<'a, Message> {
    ParamBinding::new(
        param.modulated_normalized_value(),
        param.default_normalized_value(),
        on_change,
    )
}

fn knob_cell<'a>(knob: Element<'a, Message>) -> Element<'a, Message> {
    container(knob).center_x(Length::Fill).into()
}

fn param_knob<'a>(
    label: &'a str,
    param: &FloatParam,
    palette: Palette,
    on_change: impl Fn(f32) -> Message + 'a,
    accent_color: Color,
) -> Element<'a, Message> {
    let value = param.modulated_normalized_value();
    let default_value = param.default_normalized_value();
    let value_text = param.normalized_value_to_string(value, true);

    Knob::new(
        label,
        value_text,
        value,
        default_value,
        palette,
        accent_color,
        on_change,
    )
    .view()
}

/// Create the plugin editor.
///
/// - `params`: shared automation parameters.
/// - `theme_dark`: shared flag storing the active [`ThemeMode`].
/// - `editor_state`: persistent window/editor state.
/// - `notifier`: notifier used to wake the UI thread on changes.
///
/// Returns `None` if the editor cannot be constructed.
pub(crate) fn create_editor(
    params: Arc<ImpactParams>,
    theme_dark: Arc<AtomicBool>,
    editor_state: Arc<IcedEditorState>,
    notifier: PollSubNotifier,
) -> Option<IcedEditor> {
    create_iced_editor(
        editor_state,
        EditorData { params, theme_dark },
        notifier,
        IcedNiceSettings::new()
            .with_tile("Impact")
            .with_always_redraw(true),
        |persistent_state, context| {
            let app = application(
                persistent_state,
                context,
                ImpactGui::new,
                ImpactGui::update,
                ImpactGui::view,
            )
            .theme(ImpactGui::theme)
            .scale_factor(ImpactGui::scale_factor)
            .subscription(ImpactGui::subscription);

            // Register the Phosphor icon font so the theme toggle glyphs render.
            let app = fonts().iter().fold(app, |app, font| app.font(font.bytes));

            Ok(app.run())
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_toggle_icons_resolve() {
        for name in ["moon", "sun"] {
            let icon = try_icon(Pack::Phosphor, name, Style::Regular, Size::Regular)
                .unwrap_or_else(|err| panic!("missing phosphor icon {name:?}: {err:?}"));
            assert_eq!(icon.family, "Phosphor Regular");
            assert!(char::from_u32(icon.codepoint).is_some());
        }
    }
}
