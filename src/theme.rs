use nice_plug_iced::iced::{
    Background, Border, Color, Shadow, Theme, Vector, widget::container,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub fn iced_theme(self) -> Theme {
        match self {
            Self::Light => Theme::Light,
            Self::Dark => Theme::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas: Color,
    pub surface: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    pub accent_alt: Color,
    pub accent_secondary: Color,
    pub track_bg: Color,
    pub shadow_color: Color,
}

impl Palette {
    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self {
                canvas: Color::from_rgb(0.949, 0.957, 0.973),       // #F2F4F8
                surface: Color::WHITE,                              // #FFFFFF
                border: Color::from_rgb(0.886, 0.902, 0.933),       // #E2E6EE
                text_primary: Color::from_rgb(0.118, 0.161, 0.231), // #1E293B
                text_muted: Color::from_rgb(0.392, 0.455, 0.545),   // #64748B
                accent: Color::from_rgb(0.231, 0.510, 0.965),       // #3B82F6
                accent_soft: Color::from_rgba(0.231, 0.510, 0.965, 0.10),
                accent_border: Color::from_rgba(0.231, 0.510, 0.965, 0.28),
                accent_alt: Color::from_rgb(0.486, 0.227, 0.929),    // #7C3AED
                accent_secondary: Color::from_rgb(0.168, 0.702, 0.537), // #2CC26E
                track_bg: Color::from_rgb(0.910, 0.925, 0.953),     // #E8ECF3
                shadow_color: Color::from_rgba8(15, 23, 42, 0.07),
            },
            ThemeMode::Dark => Self {
                canvas: Color::from_rgb(0.071, 0.082, 0.110),       // #12151C
                surface: Color::from_rgb(0.102, 0.122, 0.161),      // #1A1F29
                border: Color::from_rgb(0.157, 0.188, 0.251),       // #283040
                text_primary: Color::from_rgb(0.945, 0.961, 0.976), // #F1F5F9
                text_muted: Color::from_rgb(0.580, 0.639, 0.722),   // #94A3B8
                accent: Color::from_rgb(0.376, 0.647, 0.980),       // #60A5FA
                accent_soft: Color::from_rgba(0.376, 0.647, 0.980, 0.14),
                accent_border: Color::from_rgba(0.376, 0.647, 0.980, 0.35),
                accent_alt: Color::from_rgb(0.659, 0.498, 0.98),     // #A78BFA
                accent_secondary: Color::from_rgb(0.341, 0.690, 0.369), // #57D58C
                track_bg: Color::from_rgb(0.141, 0.169, 0.224),     // #242B39
                shadow_color: Color::from_rgba8(0, 0, 0, 0.43),
            },
        }
    }

    pub fn card_style(self) -> container::Style {
        container::Style {
            background: Some(Background::Color(self.surface)),
            border: Border {
                color: self.border,
                width: 1.0,
                radius: 16.0.into(),
            },
            shadow: Shadow {
                color: self.shadow_color,
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..Default::default()
        }
    }

    pub fn pill_style(self) -> container::Style {
        container::Style {
            background: Some(Background::Color(self.accent_soft)),
            border: Border {
                color: self.accent_border,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        }
    }
}
