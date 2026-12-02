//! A rotary knob widget.
//!
//! The knob renders a dial with a ring of ticks, a centered cap and a
//! colorable accent. Interaction supports drag (vertical), mouse wheel,
//! and double-click to reset to a default value. Messages are emitted as
//! normalized `0.0..=1.0` values via a caller-provided `on_change`.
//!
//! The accent color lets individual knobs be visually distinguished (e.g. one
//! color per control) while sharing palette colors.

use core::f32::consts::PI;

use nice_plug_iced::iced::{
    Alignment, Background, Border, Color, Element, Event, Length, Point, Rectangle, Renderer,
    Shadow, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget,
        layout::{Limits, Node},
        renderer::Quad,
        widget::{Tree, tree},
    },
    mouse::{self, Cursor},
    widget::{column, text},
};

use crate::theme::Palette;

const START_ANGLE: f32 = 0.75 * PI; // 135 deg (bottom-left)
const SWEEP_ANGLE: f32 = 1.5 * PI; // 270 deg clockwise
const DRAG_RANGE_PX: f32 = 200.0;
const DOUBLE_CLICK_MS: u128 = 320;

/// A labeled rotary knob. Call [`Knob::new`] then [`Knob::view`] to get an
/// Iced [`Element`].
pub struct Knob<'a, Message> {
    label: &'a str,
    value_text: String,
    value: f32,
    default_value: f32,
    size: f32,
    palette: Palette,
    accent_color: Color,
    on_change: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<'a, Message: 'a> Knob<'a, Message> {
    /// Create a new knob.
    ///
    /// - `label`: caption shown above the dial.
    /// - `value_text`: formatted current value shown below the dial.
    /// - `value`: current value, clamped to `0.0..=1.0`.
    /// - `default_value`: value used on double-click reset, clamped.
    /// - `palette`: theme colors for surface/border/track.
    /// - `accent_color`: color for active ticks and the indicator.
    /// - `on_change`: callback producing a `Message` for new normalized values.
    pub fn new(
        label: &'a str,
        value_text: String,
        value: f32,
        default_value: f32,
        palette: Palette,
        accent_color: Color,
        on_change: impl Fn(f32) -> Message + 'a,
    ) -> Self {
        Self {
            label,
            value_text,
            value: value.clamp(0.0, 1.0),
            default_value: default_value.clamp(0.0, 1.0),
            size: 60.0,
            palette,
            accent_color,
            on_change: Box::new(on_change),
        }
    }

    /// Consume the knob and produce an Iced element.
    pub fn view(self) -> Element<'a, Message> {
        let label = self.label;
        let value_text = self.value_text;
        let palette = self.palette;

        let dial = Element::new(KnobDial {
            value: self.value,
            default_value: self.default_value,
            size: self.size,
            palette,
            accent_color: self.accent_color,
            on_change: self.on_change,
        });

        column![
            text(label).size(11).color(palette.text_muted),
            dial,
            text(value_text).size(12).color(palette.text_primary),
        ]
        .align_x(Alignment::Center)
        .spacing(4)
        .into()
    }
}

#[derive(Default)]
struct KnobState {
    dragging: bool,
    drag_origin_y: f32,
    drag_origin_value: f32,
    last_click: Option<std::time::Instant>,
}

struct KnobDial<'a, Message> {
    value: f32,
    default_value: f32,
    size: f32,
    palette: Palette,
    accent_color: Color,
    on_change: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<Message> Widget<Message, Theme, Renderer> for KnobDial<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<KnobState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(KnobState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &Limits) -> Node {
        let resolved = limits.resolve(
            Length::Fixed(self.size),
            Length::Fixed(self.size),
            Size::ZERO,
        );

        Node::new(resolved)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<KnobState>();
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(cursor_in_knob) = cursor.position_in(bounds) else {
                    return;
                };
                let now = std::time::Instant::now();
                let is_double_click = match state.last_click {
                    Some(previous_click) => {
                        now.duration_since(previous_click).as_millis() < DOUBLE_CLICK_MS
                    }
                    None => false,
                };

                state.last_click = Some(now);

                if is_double_click {
                    state.dragging = false;
                    shell.publish((self.on_change)(self.default_value));
                    shell.capture_event();
                    return;
                }

                state.dragging = true;
                state.drag_origin_y = cursor_in_knob.y;
                state.drag_origin_value = self.value;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if !state.dragging {
                    return;
                }

                let cursor_y_in_knob = position.y - bounds.y;
                let travelled_px = state.drag_origin_y - cursor_y_in_knob;
                let next_value =
                    (state.drag_origin_value + travelled_px / DRAG_RANGE_PX).clamp(0.0, 1.0);

                shell.publish((self.on_change)(next_value));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if !cursor.is_over(bounds) {
                    return;
                }

                let wheel_step = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y * 0.03,
                    mouse::ScrollDelta::Pixels { y, .. } => *y * 0.002,
                };

                let next_value = (self.value + wheel_step).clamp(0.0, 1.0);

                shell.publish((self.on_change)(next_value));
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &nice_plug_iced::iced::advanced::renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<KnobState>();
        let bounds = layout.bounds();
        let center = Point::new(
            bounds.x + bounds.width * 0.5,
            bounds.y + bounds.height * 0.5,
        );

        let outer_r = bounds.width.min(bounds.height) * 0.5 - 2.0;
        let cap_r = outer_r * 0.72;
        let hovered = cursor.is_over(bounds) || state.dragging;

        let ring_steps = 20usize;
        let ring_r = outer_r - 1.5;

        for i in 0..=ring_steps {
            let frac = i as f32 / ring_steps as f32;
            let angle = START_ANGLE + SWEEP_ANGLE * frac;
            let active = frac <= self.value + 0.001;
            let dot_r = if active { 2.0 } else { 1.5 };
            let dot_pos = Point::new(
                center.x + angle.cos() * ring_r - dot_r,
                center.y + angle.sin() * ring_r - dot_r,
            );

            renderer.fill_quad(
                Quad {
                    bounds: Rectangle::new(dot_pos, Size::new(dot_r * 2.0, dot_r * 2.0)),
                    border: Border {
                        radius: dot_r.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                Background::Color(if active {
                    self.accent_color
                } else {
                    self.palette.track_bg
                }),
            );
        }

        renderer.fill_quad(
            Quad {
                bounds: Rectangle::new(
                    Point::new(center.x - cap_r, center.y - cap_r),
                    Size::new(cap_r * 2.0, cap_r * 2.0),
                ),
                border: Border {
                    color: if hovered {
                        self.accent_color
                    } else {
                        self.palette.border
                    },
                    width: 1.2,
                    radius: cap_r.into(),
                },
                shadow: Shadow {
                    color: self.palette.shadow_color,
                    offset: Vector::new(0.0, 3.0),
                    blur_radius: 10.0,
                },
                ..Default::default()
            },
            Background::Color(self.palette.surface),
        );

        let angle = START_ANGLE + SWEEP_ANGLE * self.value;
        let dot_dist = cap_r * 0.58;
        let ind_r = 2.8;
        let ind_pos = Point::new(
            center.x + angle.cos() * dot_dist - ind_r,
            center.y + angle.sin() * dot_dist - ind_r,
        );

        renderer.fill_quad(
            Quad {
                bounds: Rectangle::new(ind_pos, Size::new(ind_r * 2.0, ind_r * 2.0)),
                border: Border {
                    radius: ind_r.into(),
                    ..Default::default()
                },
                ..Default::default()
            },
            Background::Color(Color {
                ..self.accent_color
            }),
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<KnobState>();

        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}
