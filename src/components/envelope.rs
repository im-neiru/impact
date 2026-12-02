use core::f32::consts::TAU;
use std::time::Instant;

use nice_plug_iced::iced::{
    Color, Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget,
        graphics::geometry::Renderer as _,
        layout::{Limits, Node},
        renderer::Style,
        widget::{Tree, tree},
    },
    mouse::{self, Cursor},
    widget::canvas::{Frame, LineDash, Path, Stroke, Text},
};

use crate::theme::Palette;

const PAD_X: f32 = 8.0;
const PAD_Y: f32 = 10.0;
const SAMPLE_COUNT: usize = 96;
const VIEW_PAD_MS: f32 = 60.0;
const GRID_LINE_WIDTH: f32 = 1.0;
const PITCH_LINE_WIDTH: f32 = 2.0;
const CURVE_LINE_WIDTH: f32 = 1.5;
const WAVE_LINE_WIDTH: f32 = 1.25;
const WAVE_BODY_ALPHA: f32 = 0.4;
const WAVE_NOISE_ALPHA: f32 = 0.55;
const AMPLITUDE_FILL_ALPHA: f32 = 0.25;
const NOISE_FILL_ALPHA: f32 = 0.22;
const NOISE_GAIN: f32 = 0.45;
const AXIS_LINE_WIDTH: f32 = 1.0;
const AXIS_DASH: [f32; 2] = [4.0, 4.0];
const AXIS_TICK: f32 = 4.0;
const AXIS_LABEL_SIZE: f32 = 9.0;
const WAVE_MAX_STEP_MS: f32 = 0.5;
const WAVE_POINTS_PER_CYCLE: f32 = 10.0;
const AMP_HANDLE_T: f32 = 0.4;
const GRAB_RADIUS: f32 = 10.0;
const DRAG_RANGE_PX: f32 = 200.0;
const DOUBLE_CLICK_MS: u128 = 320;
const READOUT_SIZE: f32 = 11.0;
const READOUT_PAD_X: f32 = 9.0;
const READOUT_HEIGHT: f32 = 18.0;
const READOUT_CHAR_WIDTH: f32 = 6.2;

/// A parameter the envelope can drive by dragging its handle.
pub struct ParamBinding<'a, Message> {
    /// Current normalized value (0..1).
    pub value: f32,
    /// Normalized value used for double-click resets.
    pub default: f32,
    pub on_change: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<'a, Message> ParamBinding<'a, Message> {
    pub fn new(value: f32, default: f32, on_change: impl Fn(f32) -> Message + 'a) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            default: default.clamp(0.0, 1.0),
            on_change: Box::new(on_change),
        }
    }
}

pub struct EnvelopeView<'a, Message> {
    pub start_hz: f32,
    pub end_hz: f32,
    pub pitch_decay_ms: f32,
    pub pitch_curve: f32,
    pub amp_decay_ms: f32,
    pub noise_amount: f32,
    pub noise_decay_ms: f32,
    pub palette: Palette,
    pub amp_decay: ParamBinding<'a, Message>,
    pub pitch_decay: ParamBinding<'a, Message>,
    pub noise_level: ParamBinding<'a, Message>,
    pub noise_time: ParamBinding<'a, Message>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handle {
    Amp,
    Pitch,
    Noise,
}

impl Handle {
    fn all() -> [Handle; 3] {
        [Handle::Amp, Handle::Pitch, Handle::Noise]
    }
}

#[derive(Default)]
struct EnvelopeState {
    dragging: Option<Handle>,
    origin: Point,
    origin_values: [f32; 2],
    origin_plain: [f32; 2],
    last_click: Option<(Instant, Handle)>,
}

impl<'a, Message: 'a> EnvelopeView<'a, Message> {
    pub fn view(self) -> Element<'a, Message> {
        Element::new(self)
    }

    fn duration_ms(&self) -> f32 {
        self.amp_decay_ms.max(120.0) + VIEW_PAD_MS
    }

    fn amplitude_at(&self, time_ms: f32) -> f32 {
        (-4.5 * time_ms / self.amp_decay_ms.max(15.0)).exp()
    }

    /// The amplitude envelope including the 1 ms attack, matching the synth.
    fn amplitude_env_at(&self, time_ms: f32) -> f32 {
        (time_ms / 1.0).min(1.0) * self.amplitude_at(time_ms)
    }

    fn noise_at(&self, time_ms: f32) -> f32 {
        (-4.5 * time_ms / self.noise_decay_ms.max(2.0)).exp() * self.noise_amount.clamp(0.0, 1.0)
    }

    fn pitch_hz_at(&self, time_ms: f32) -> f32 {
        let pitch_span = (self.start_hz - self.end_hz).max(1.0);
        let norm = (-time_ms / self.pitch_decay_ms.max(3.0))
            .exp()
            .powf(self.pitch_curve.max(0.1));
        self.end_hz + pitch_span * norm
    }

    fn pitch_height_at(&self, time_ms: f32) -> f32 {
        ((self.pitch_hz_at(time_ms) - 30.0) / 570.0).clamp(0.0, 1.0)
    }

    fn sample_points(&self, plot: Plot, height_at: impl Fn(&Self, f32) -> f32) -> Vec<Point> {
        let duration_ms = self.duration_ms();
        (0..=SAMPLE_COUNT)
            .map(|index| {
                let frac = index as f32 / SAMPLE_COUNT as f32;
                let height = height_at(self, frac * duration_ms);
                plot.point_at(frac, height)
            })
            .collect()
    }

    fn handle_position(&self, handle: Handle, plot: Plot) -> Point {
        let duration_ms = self.duration_ms();
        match handle {
            Handle::Amp => {
                let time_ms = AMP_HANDLE_T * self.amp_decay_ms;
                let frac = (time_ms / duration_ms).clamp(0.0, 1.0);
                plot.point_at(frac, self.amplitude_at(time_ms))
            }
            Handle::Pitch => {
                let time_ms = self.pitch_decay_ms;
                let frac = (time_ms / duration_ms).clamp(0.0, 1.0);
                plot.point_at(frac, self.pitch_height_at(time_ms))
            }
            Handle::Noise => plot.point_at(0.0, self.noise_amount.clamp(0.0, 1.0)),
        }
    }

    fn handle_at(&self, local: Point, plot: Plot) -> Option<Handle> {
        Handle::all()
            .into_iter()
            .map(|handle| (handle, self.handle_position(handle, plot)))
            .filter(|(_, position)| distance_sq(*position, local) <= GRAB_RADIUS * GRAB_RADIUS)
            .min_by(|a, b| {
                let da = distance_sq(a.1, local);
                let db = distance_sq(b.1, local);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(handle, _)| handle)
    }

    fn origin_values(&self, handle: Handle) -> [f32; 2] {
        match handle {
            Handle::Amp => [self.amp_decay.value, 0.0],
            Handle::Pitch => [self.pitch_decay.value, 0.0],
            Handle::Noise => [self.noise_level.value, self.noise_time.value],
        }
    }

    fn origin_plain_values(&self, handle: Handle) -> [f32; 2] {
        match handle {
            Handle::Amp => [self.amp_decay_ms, 0.0],
            Handle::Pitch => [self.pitch_decay_ms, 0.0],
            Handle::Noise => [self.noise_amount, self.noise_decay_ms],
        }
    }

    fn publish(&self, handle: Handle, values: [f32; 2], shell: &mut Shell<'_, Message>) {
        match handle {
            Handle::Amp => shell.publish((self.amp_decay.on_change)(values[0].clamp(0.0, 1.0))),
            Handle::Pitch => shell.publish((self.pitch_decay.on_change)(values[0].clamp(0.0, 1.0))),
            Handle::Noise => {
                shell.publish((self.noise_level.on_change)(values[0].clamp(0.0, 1.0)));
                shell.publish((self.noise_time.on_change)(values[1].clamp(0.0, 1.0)));
            }
        }
    }

    fn publish_default(&self, handle: Handle, shell: &mut Shell<'_, Message>) {
        let values = match handle {
            Handle::Amp => [self.amp_decay.default, 0.0],
            Handle::Pitch => [self.pitch_decay.default, 0.0],
            Handle::Noise => [self.noise_level.default, self.noise_time.default],
        };
        self.publish(handle, values, shell);
    }

    fn draw_grid(&self, frame: &mut Frame, plot: Plot) {
        let grid_color = self.palette.border;

        for frac in [0.25, 0.5, 0.75] {
            let horizontal = Path::line(
                Point::new(plot.left, plot.top + plot.height * frac),
                Point::new(plot.left + plot.width, plot.top + plot.height * frac),
            );

            let vertical = Path::line(
                Point::new(plot.left + plot.width * frac, plot.top),
                Point::new(plot.left + plot.width * frac, plot.bottom()),
            );

            frame.stroke(&horizontal, stroke(grid_color, GRID_LINE_WIDTH));
            frame.stroke(&vertical, stroke(grid_color, GRID_LINE_WIDTH));
        }

        // Time axis along the bottom of the plot.
        let baseline = plot.bottom();
        frame.stroke(
            &Path::line(
                Point::new(plot.left, baseline),
                Point::new(plot.left + plot.width, baseline),
            ),
            dashed_stroke(grid_color, AXIS_LINE_WIDTH),
        );
        frame.stroke(
            &Path::line(
                Point::new(plot.left, baseline - AXIS_TICK),
                Point::new(plot.left, baseline),
            ),
            stroke(grid_color, GRID_LINE_WIDTH),
        );
        frame.stroke(
            &Path::line(
                Point::new(plot.left + plot.width, baseline - AXIS_TICK),
                Point::new(plot.left + plot.width, baseline),
            ),
            stroke(grid_color, GRID_LINE_WIDTH),
        );

        let axis_color = Color {
            a: 0.85,
            ..self.palette.text_muted
        };
        frame.fill_text(Text {
            content: "0 ms".to_string(),
            position: Point::new(plot.left + 2.0, baseline - 14.0),
            color: axis_color,
            size: Pixels(AXIS_LABEL_SIZE),
            ..Default::default()
        });
        frame.fill_text(Text {
            content: format!("{:.0} ms", self.duration_ms()),
            position: Point::new(plot.left + plot.width - 14.0, baseline - 14.0),
            color: axis_color,
            size: Pixels(AXIS_LABEL_SIZE),
            ..Default::default()
        });
    }

    /// The synthesized waveform itself: pitch sweep, amplitude envelope and
    /// noise, centered inside the amplitude fill so the envelope literally
    /// bounds it.
    fn wave_points(&self, plot: Plot, with_noise: bool) -> Vec<Point> {
        let duration_ms = self.duration_ms();
        let mut points = Vec::new();
        let mut time_ms = 0.0;
        let mut phase: f32 = 0.0;
        let mut index = 0u32;

        while time_ms <= duration_ms {
            let freq = self.pitch_hz_at(time_ms).max(1.0);
            let env = self.amplitude_env_at(time_ms);
            let center = plot.bottom() - 0.5 * env * plot.height;
            let half = 0.5 * env * plot.height;
            let noise =
                noise_sample(index) * self.noise_at(time_ms) * NOISE_GAIN * 0.5 * plot.height;
            let y = if with_noise {
                (center - phase.sin() * half - noise).clamp(plot.top, plot.bottom())
            } else {
                (center - phase.sin() * half).clamp(plot.top, plot.bottom())
            };
            let x = plot.left + (time_ms / duration_ms) * plot.width;
            points.push(Point::new(x, y));

            let step = (1000.0 / (freq * WAVE_POINTS_PER_CYCLE)).clamp(0.02, WAVE_MAX_STEP_MS);
            time_ms += step;
            phase += freq * TAU * step * 0.001;
            index = index.wrapping_add(1);
        }

        points
    }

    fn draw_wave(&self, frame: &mut Frame, plot: Plot) {
        let points = self.wave_points(plot, false);
        frame.stroke(
            &line_path(&points),
            Stroke::default()
                .with_color(Color {
                    a: WAVE_BODY_ALPHA,
                    ..self.palette.accent
                })
                .with_width(WAVE_LINE_WIDTH),
        );

        if self.noise_amount > 0.005 {
            let noise_points = self.wave_points(plot, true);
            frame.stroke(
                &line_path(&noise_points),
                Stroke::default()
                    .with_color(Color {
                        a: WAVE_NOISE_ALPHA,
                        ..self.palette.text_muted
                    })
                    .with_width(WAVE_LINE_WIDTH),
            );
        }
    }

    fn draw_amplitude(&self, frame: &mut Frame, plot: Plot) {
        let points = self.sample_points(plot, |envelope, time_ms| envelope.amplitude_at(time_ms));
        let fill_color = Color {
            a: AMPLITUDE_FILL_ALPHA,
            ..self.palette.accent_soft
        };

        frame.fill(&area_path(&points, plot.bottom()), fill_color);
        frame.stroke(
            &line_path(&points),
            stroke(self.palette.accent_soft, CURVE_LINE_WIDTH),
        );
    }

    fn draw_noise(&self, frame: &mut Frame, plot: Plot) {
        if self.noise_amount <= 0.005 {
            return;
        }

        let points = self.sample_points(plot, |envelope, time_ms| envelope.noise_at(time_ms));
        let fill_color = Color {
            a: NOISE_FILL_ALPHA,
            ..self.palette.text_muted
        };

        frame.fill(&area_path(&points, plot.bottom()), fill_color);
    }

    fn draw_pitch(&self, frame: &mut Frame, plot: Plot) {
        let points =
            self.sample_points(plot, |envelope, time_ms| envelope.pitch_height_at(time_ms));

        frame.stroke(
            &line_path(&points),
            stroke(self.palette.accent, PITCH_LINE_WIDTH),
        );
    }

    fn draw_readout(
        &self,
        frame: &mut Frame,
        plot: Plot,
        cursor: Point,
        dragging: Option<Handle>,
        hovered: Option<Handle>,
        state: &EnvelopeState,
    ) {
        let frac = ((cursor.x - plot.left) / plot.width).clamp(0.0, 1.0);
        let time_ms = frac * self.duration_ms();
        let x = plot.left + frac * plot.width;
        let active = dragging.or(hovered);

        let guide = Color {
            a: 0.45,
            ..self.palette.accent
        };
        frame.stroke(
            &Path::line(Point::new(x, plot.top), Point::new(x, plot.bottom())),
            if dragging.is_some() {
                dashed_stroke(guide, 1.0)
            } else {
                stroke(guide, 1.0)
            },
        );

        let marker_y = plot.bottom() - self.amplitude_at(time_ms) * plot.height;
        frame.fill(
            &Path::circle(Point::new(x, marker_y), 3.0),
            Color {
                a: 0.9,
                ..self.palette.accent
            },
        );

        let label = if let Some(handle) = active {
            if dragging == Some(handle) {
                match handle {
                    Handle::Amp => {
                        format!("Amp +{:.0} ms", self.amp_decay_ms - state.origin_plain[0])
                    }
                    Handle::Pitch => format!(
                        "Pitch +{:.0} ms",
                        self.pitch_decay_ms - state.origin_plain[0]
                    ),
                    Handle::Noise => format!(
                        "Noise +{:.0}% · +{:.0} ms",
                        (self.noise_amount - state.origin_plain[0]) * 100.0,
                        self.noise_decay_ms - state.origin_plain[1]
                    ),
                }
            } else {
                match handle {
                    Handle::Amp => format!("Amp {:.0} ms", self.amp_decay_ms),
                    Handle::Pitch => format!("Pitch {:.0} ms", self.pitch_decay_ms),
                    Handle::Noise => format!(
                        "Noise {:.0}% · {:.0} ms",
                        self.noise_amount * 100.0,
                        self.noise_decay_ms
                    ),
                }
            }
        } else {
            format!(
                "{:.0} ms · {:.0} Hz · {:.0}%",
                time_ms,
                self.pitch_hz_at(time_ms),
                self.amplitude_at(time_ms) * 100.0
            )
        };

        let width = (label.chars().count() as f32 * READOUT_CHAR_WIDTH + READOUT_PAD_X * 2.0)
            .clamp(96.0, 200.0);
        let max_left = (plot.left + plot.width - width).max(plot.left);
        let left = (x - width * 0.5).clamp(plot.left, max_left);
        let top = plot.top + 4.0;

        let chip = Path::rounded_rectangle(
            Point::new(left, top),
            Size::new(width, READOUT_HEIGHT),
            6.0.into(),
        );
        frame.fill(
            &chip,
            Color {
                a: 0.92,
                ..self.palette.surface
            },
        );
        frame.stroke(&chip, stroke(self.palette.border, 1.0));
        frame.fill_text(Text {
            content: label,
            position: Point::new(left + READOUT_PAD_X, top + 3.0),
            color: self.palette.text_primary,
            size: Pixels(READOUT_SIZE),
            ..Default::default()
        });
    }

    fn draw_handles(
        &self,
        frame: &mut Frame,
        plot: Plot,
        cursor: Option<Point>,
        dragging: Option<Handle>,
    ) {
        for handle in Handle::all() {
            let position = self.handle_position(handle, plot);
            let active = dragging == Some(handle)
                || cursor.is_some_and(|point| distance_sq(point, position) <= GRAB_RADIUS.powi(2));

            let radius = if active { 6.5 } else { 5.5 };
            let border = if active {
                match handle {
                    Handle::Amp => self.palette.accent,
                    Handle::Pitch => self.palette.accent_alt,
                    Handle::Noise => self.palette.accent,
                }
            } else {
                self.palette.accent_border
            };

            frame.fill(&Path::circle(position, radius), self.palette.surface);
            frame.stroke(
                &Path::circle(position, radius),
                stroke(border, if active { 2.0 } else { 1.5 }),
            );
            frame.fill(
                &Path::circle(position, radius * 0.38),
                if active {
                    match handle {
                        Handle::Amp => self.palette.accent,
                        Handle::Pitch => self.palette.accent_alt,
                        Handle::Noise => self.palette.accent,
                    }
                } else {
                    self.palette.accent_soft
                },
            );
        }
    }
}

fn distance_sq(a: Point, b: Point) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

fn noise_sample(index: u32) -> f32 {
    let mut x = index.wrapping_mul(0x9E37_79B9).wrapping_add(0x85EB_CA77);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FE3_52D5);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

#[derive(Clone, Copy)]
struct Plot {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl Plot {
    fn inside(size: Size) -> Self {
        Self {
            left: PAD_X,
            top: PAD_Y,
            width: (size.width - PAD_X * 2.0).max(1.0),
            height: (size.height - PAD_Y * 2.0).max(1.0),
        }
    }

    fn bottom(&self) -> f32 {
        self.top + self.height
    }

    fn point_at(&self, frac: f32, height_norm: f32) -> Point {
        Point::new(
            self.left + frac * self.width,
            self.bottom() - height_norm * self.height,
        )
    }
}

fn area_path(points: &[Point], baseline_y: f32) -> Path {
    Path::new(|builder| {
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return;
        };

        builder.move_to(Point::new(first.x, baseline_y));

        for point in points {
            builder.line_to(*point);
        }

        builder.line_to(Point::new(last.x, baseline_y));
        builder.close();
    })
}

fn line_path(points: &[Point]) -> Path {
    Path::new(|builder| {
        for (index, point) in points.iter().enumerate() {
            if index == 0 {
                builder.move_to(*point);
            } else {
                builder.line_to(*point);
            }
        }
    })
}

fn stroke(color: Color, width: f32) -> Stroke<'static> {
    Stroke::default().with_color(color).with_width(width)
}

fn dashed_stroke(color: Color, width: f32) -> Stroke<'static> {
    let mut dashed = Stroke::default().with_color(color).with_width(width);
    dashed.line_dash = LineDash {
        segments: &AXIS_DASH,
        offset: 0,
    };
    dashed
}

impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for EnvelopeView<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<EnvelopeState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(EnvelopeState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &Limits) -> Node {
        let resolved = limits.resolve(Length::Fill, Length::Fill, Size::ZERO);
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
        let state = tree.state.downcast_mut::<EnvelopeState>();
        let bounds = layout.bounds();
        let plot = Plot::inside(bounds.size());

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(local) = cursor.position_in(bounds) else {
                    return;
                };
                let Some(handle) = self.handle_at(local, plot) else {
                    return;
                };
                let Some(absolute) = cursor.position() else {
                    return;
                };

                let now = Instant::now();
                let double_click = matches!(
                    state.last_click,
                    Some((previous, previous_handle))
                        if previous_handle == handle
                            && now.duration_since(previous).as_millis() < DOUBLE_CLICK_MS
                );
                state.last_click = Some((now, handle));

                if double_click {
                    state.dragging = None;
                    self.publish_default(handle, shell);
                    shell.capture_event();
                    return;
                }

                state.dragging = Some(handle);
                state.origin = absolute;
                state.origin_values = self.origin_values(handle);
                state.origin_plain = self.origin_plain_values(handle);
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let Some(handle) = state.dragging else {
                    return;
                };

                let dx = position.x - state.origin.x;
                let dy = position.y - state.origin.y;
                let values = match handle {
                    Handle::Amp => [
                        state.origin_values[0] + dx / DRAG_RANGE_PX,
                        state.origin_values[1],
                    ],
                    Handle::Pitch => [
                        state.origin_values[0] + dx / DRAG_RANGE_PX,
                        state.origin_values[1],
                    ],
                    // The noise handle is two dimensional: vertical is the level,
                    // horizontal is the decay.
                    Handle::Noise => [
                        state.origin_values[0] - dy / DRAG_RANGE_PX,
                        state.origin_values[1] + dx / DRAG_RANGE_PX,
                    ],
                };

                self.publish(handle, values, shell);
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging.take().is_some() {
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let Some(local) = cursor.position_in(bounds) else {
                    return;
                };
                let Some(handle) = self.handle_at(local, plot) else {
                    return;
                };

                let step = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y * 0.03,
                    mouse::ScrollDelta::Pixels { y, .. } => *y * 0.002,
                };

                let mut values = self.origin_values(handle);
                values[0] += step;
                self.publish(handle, values, shell);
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
        _style: &Style,
        layout: Layout<'_>,
        cursor: Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<EnvelopeState>();
        let bounds = layout.bounds();
        let plot = Plot::inside(bounds.size());
        let mut frame = Frame::new(renderer, bounds.size());

        let local_cursor = cursor.position().map(|point| {
            Point::new(
                (point.x - bounds.x).clamp(0.0, bounds.width),
                (point.y - bounds.y).clamp(0.0, bounds.height),
            )
        });

        self.draw_grid(&mut frame, plot);
        self.draw_wave(&mut frame, plot);
        self.draw_amplitude(&mut frame, plot);
        self.draw_noise(&mut frame, plot);
        self.draw_pitch(&mut frame, plot);

        let hovered = local_cursor.and_then(|point| self.handle_at(point, plot));
        let dragging = state.dragging;

        if let Some(cursor) = local_cursor {
            self.draw_readout(&mut frame, plot, cursor, dragging, hovered, state);
        }

        self.draw_handles(&mut frame, plot, local_cursor, state.dragging);

        let geometry = frame.into_geometry();
        renderer.with_translation(Vector::new(bounds.x, bounds.y), |renderer| {
            renderer.draw_geometry(geometry);
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<EnvelopeState>();

        if state.dragging.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeMode;

    const ENVELOPE_HEIGHT: f32 = 96.0;

    fn view(
        amp_decay_ms: f32,
        pitch_decay_ms: f32,
        noise_amount: f32,
        noise_decay_ms: f32,
    ) -> EnvelopeView<'static, f32> {
        EnvelopeView {
            start_hz: 240.0,
            end_hz: 48.0,
            pitch_decay_ms,
            pitch_curve: 1.0,
            amp_decay_ms,
            noise_amount,
            noise_decay_ms,
            palette: Palette::from_mode(ThemeMode::Dark),
            amp_decay: ParamBinding::new(0.5, 0.5, |value| value),
            pitch_decay: ParamBinding::new(0.5, 0.5, |value| value),
            noise_level: ParamBinding::new(0.5, 0.5, |value| value),
            noise_time: ParamBinding::new(0.5, 0.5, |value| value),
        }
    }

    #[test]
    fn handles_stay_inside_the_plot_and_are_grabbable() {
        let plot = Plot::inside(Size::new(572.0, ENVELOPE_HEIGHT));

        for amp_decay_ms in [40.0, 280.0, 1000.0] {
            for pitch_decay_ms in [5.0, 28.0, 150.0] {
                for noise_amount in [0.0, 0.12, 1.0] {
                    for noise_decay_ms in [3.0, 12.0, 60.0] {
                        let view = view(amp_decay_ms, pitch_decay_ms, noise_amount, noise_decay_ms);

                        for handle in Handle::all() {
                            let position = view.handle_position(handle, plot);

                            assert!(
                                position.x >= plot.left && position.x <= plot.left + plot.width,
                                "{handle:?} handle outside plot horizontally at {amp_decay_ms}/{pitch_decay_ms}/{noise_decay_ms}: {position:?}"
                            );
                            assert!(
                                position.y >= plot.top && position.y <= plot.bottom(),
                                "{handle:?} handle outside plot vertically at {amp_decay_ms}/{pitch_decay_ms}/{noise_decay_ms}: {position:?}"
                            );
                            assert_eq!(
                                view.handle_at(position, plot),
                                Some(handle),
                                "{handle:?} handle not grabbable at {amp_decay_ms}/{pitch_decay_ms}/{noise_decay_ms}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn wave_fills_the_view_without_exploding() {
        let plot = Plot::inside(Size::new(572.0, ENVELOPE_HEIGHT));

        for amp_decay_ms in [40.0, 280.0, 1000.0] {
            for start_hz in [80.0, 240.0, 600.0] {
                let mut view = view(amp_decay_ms, 28.0, 1.0, 12.0);
                view.start_hz = start_hz;

                let points = view.wave_points(plot, false);

                assert!(
                    points.len() > 100,
                    "wave is under-sampled at {amp_decay_ms}/{start_hz}: {} points",
                    points.len()
                );
                assert!(
                    points.len() < 10_000,
                    "wave is over-sampled at {amp_decay_ms}/{start_hz}: {} points",
                    points.len()
                );

                for point in &points {
                    assert!(point.x.is_finite() && point.y.is_finite());
                    assert!(point.y >= plot.top && point.y <= plot.bottom());
                }
            }
        }
    }
}
