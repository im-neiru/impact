use nice_plug_iced::iced::{
    Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Layout, Renderer as _, Widget,
        graphics::geometry::Renderer as _,
        layout::{Limits, Node},
        renderer::Style,
        widget::Tree,
    },
    mouse::Cursor,
    widget::canvas::{Frame, Path, Stroke},
};

use crate::theme::Palette;

const ENVELOPE_HEIGHT: f32 = 112.0;
const PAD_X: f32 = 8.0;
const PAD_Y: f32 = 10.0;
const SAMPLE_COUNT: usize = 96;
const GRID_LINE_WIDTH: f32 = 1.0;
const PITCH_LINE_WIDTH: f32 = 2.0;
const CURVE_LINE_WIDTH: f32 = 1.5;
const AMPLITUDE_FILL_ALPHA: f32 = 0.25;
const NOISE_FILL_ALPHA: f32 = 0.22;

pub struct EnvelopeView {
    pub start_hz: f32,
    pub end_hz: f32,
    pub pitch_decay_ms: f32,
    pub pitch_curve: f32,
    pub amp_decay_ms: f32,
    pub noise_amount: f32,
    pub noise_decay_ms: f32,
    pub palette: Palette,
}

impl EnvelopeView {
    pub fn view<'a, Message: 'a>(self) -> Element<'a, Message> {
        Element::new(self)
    }

    fn duration_ms(&self) -> f32 {
        self.amp_decay_ms.max(120.0)
    }

    fn amplitude_at(&self, time_ms: f32) -> f32 {
        (-4.5 * time_ms / self.amp_decay_ms.max(15.0)).exp()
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

            frame.stroke(&horizontal, grid_stroke(grid_color));
            frame.stroke(&vertical, grid_stroke(grid_color));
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
            curve_stroke(self.palette.accent_soft, CURVE_LINE_WIDTH),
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
            curve_stroke(self.palette.accent, PITCH_LINE_WIDTH),
        );
    }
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

fn grid_stroke(color: Color) -> Stroke<'static> {
    Stroke::default()
        .with_color(color)
        .with_width(GRID_LINE_WIDTH)
}

fn curve_stroke(color: Color, width: f32) -> Stroke<'static> {
    Stroke::default().with_color(color).with_width(width)
}

impl<Message> Widget<Message, Theme, Renderer> for EnvelopeView {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(ENVELOPE_HEIGHT))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &Limits) -> Node {
        let resolved = limits.resolve(Length::Fill, Length::Fixed(ENVELOPE_HEIGHT), Size::ZERO);
        Node::new(resolved)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &Style,
        layout: Layout<'_>,
        _cursor: Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let plot = Plot::inside(bounds.size());
        let mut frame = Frame::new(renderer, bounds.size());

        self.draw_grid(&mut frame, plot);
        self.draw_amplitude(&mut frame, plot);
        self.draw_noise(&mut frame, plot);
        self.draw_pitch(&mut frame, plot);

        let geometry = frame.into_geometry();
        renderer.with_translation(Vector::new(bounds.x, bounds.y), |renderer| {
            renderer.draw_geometry(geometry);
        });
    }
}
