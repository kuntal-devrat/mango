//! Visual effects, borders, backgrounds, shadows, masks, filters, and blend mode enums.

use mango_core::Color;

use crate::values::gradient::Gradient;
use crate::values::length::Length;

/// CSS `border-style` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderStyle {
    #[default]
    None,
    Solid,
    Dashed,
    Dotted,
    Double,
    Hidden,
    Groove,
    Ridge,
    Inset,
    Outset,
    Auto,
}

/// CSS `background-repeat` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundRepeat {
    #[default]
    Repeat,
    RepeatX,
    RepeatY,
    NoRepeat,
}

/// CSS `background-attachment` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundAttachment {
    #[default]
    Scroll,
    Fixed,
    Local,
}

impl BackgroundAttachment {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "scroll" => Some(Self::Scroll),
            "fixed" => Some(Self::Fixed),
            "local" => Some(Self::Local),
            _ => None,
        }
    }
}

/// CSS `background-origin` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundOrigin {
    BorderBox,
    #[default]
    PaddingBox,
    ContentBox,
}

impl BackgroundOrigin {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "border-box" => Some(Self::BorderBox),
            "padding-box" => Some(Self::PaddingBox),
            "content-box" => Some(Self::ContentBox),
            _ => None,
        }
    }
}

/// CSS `background-clip` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundClip {
    #[default]
    BorderBox,
    PaddingBox,
    ContentBox,
    Text,
    BorderArea,
    BorderAreaText,
}

impl BackgroundClip {
    pub fn parse(s: &str) -> Option<Self> {
        let normalized: Vec<String> = s
            .split_whitespace()
            .map(|p| p.to_ascii_lowercase())
            .collect();
        match normalized.as_slice() {
            [a] => match a.as_str() {
                "border-box" => Some(Self::BorderBox),
                "padding-box" => Some(Self::PaddingBox),
                "content-box" => Some(Self::ContentBox),
                "text" => Some(Self::Text),
                "border-area" => Some(Self::BorderArea),
                _ => None,
            },
            [a, b]
                if (a == "border-area" && b == "text") || (a == "text" && b == "border-area") =>
            {
                Some(Self::BorderAreaText)
            }
            _ => None,
        }
    }
}

/// CSS blend mode for `mix-blend-mode` and `background-blend-mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl BlendMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "normal" => Some(Self::Normal),
            "multiply" => Some(Self::Multiply),
            "screen" => Some(Self::Screen),
            "overlay" => Some(Self::Overlay),
            "darken" => Some(Self::Darken),
            "lighten" => Some(Self::Lighten),
            "color-dodge" => Some(Self::ColorDodge),
            "color-burn" => Some(Self::ColorBurn),
            "hard-light" => Some(Self::HardLight),
            "soft-light" => Some(Self::SoftLight),
            "difference" => Some(Self::Difference),
            "exclusion" => Some(Self::Exclusion),
            "hue" => Some(Self::Hue),
            "saturation" => Some(Self::Saturation),
            "color" => Some(Self::Color),
            "luminosity" => Some(Self::Luminosity),
            _ => None,
        }
    }
}

/// CSS `background-size` property values.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum BackgroundSize {
    #[default]
    Auto,
    Cover,
    Contain,
    Explicit(Length, Length),
}

/// A single CSS background layer in a multiple background declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundLayer {
    pub image: Option<String>,
    pub gradient: Option<Box<Gradient>>,
    pub repeat: BackgroundRepeat,
    pub size: BackgroundSize,
    pub position: (Length, Length),
    pub attachment: BackgroundAttachment,
    pub origin: BackgroundOrigin,
    pub clip: BackgroundClip,
    pub blend_mode: BlendMode,
}

impl Default for BackgroundLayer {
    fn default() -> Self {
        Self {
            image: None,
            gradient: None,
            repeat: BackgroundRepeat::Repeat,
            size: BackgroundSize::Auto,
            position: (Length::Px(0.0), Length::Px(0.0)),
            attachment: BackgroundAttachment::Scroll,
            origin: BackgroundOrigin::PaddingBox,
            clip: BackgroundClip::BorderBox,
            blend_mode: BlendMode::Normal,
        }
    }
}

/// CSS `border-image-repeat` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderImageRepeat {
    #[default]
    Stretch,
    Repeat,
    Round,
    Space,
}

impl BorderImageRepeat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "stretch" => Some(Self::Stretch),
            "repeat" => Some(Self::Repeat),
            "round" => Some(Self::Round),
            "space" => Some(Self::Space),
            _ => None,
        }
    }
}

/// CSS `border-image` properties.
#[derive(Debug, Clone, PartialEq)]
pub struct BorderImage {
    pub source: Option<String>,
    pub gradient: Option<Box<Gradient>>,
    pub slice: [Length; 4],
    pub fill: bool,
    pub width: [Length; 4],
    pub outset: [Length; 4],
    pub repeat_h: BorderImageRepeat,
    pub repeat_v: BorderImageRepeat,
}

impl Default for BorderImage {
    fn default() -> Self {
        Self {
            source: None,
            gradient: None,
            slice: [Length::Percent(100.0); 4],
            fill: false,
            width: [Length::Px(1.0); 4],
            outset: [Length::Px(0.0); 4],
            repeat_h: BorderImageRepeat::Stretch,
            repeat_v: BorderImageRepeat::Stretch,
        }
    }
}

/// CSS `mask-composite` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MaskComposite {
    #[default]
    Add,
    Subtract,
    Intersect,
    Exclude,
}

impl MaskComposite {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "add" => Some(Self::Add),
            "subtract" => Some(Self::Subtract),
            "intersect" => Some(Self::Intersect),
            "exclude" => Some(Self::Exclude),
            _ => None,
        }
    }
}

/// CSS `isolation` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Isolation {
    #[default]
    Auto,
    Isolate,
}

impl Isolation {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "isolate" => Some(Self::Isolate),
            _ => None,
        }
    }
}

/// CSS `box-shadow` property value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur_radius: f32,
    pub spread_radius: f32,
    pub color: Color,
    pub inset: bool,
}

/// CSS `text-shadow` property value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur_radius: f32,
    pub color: Color,
}

/// CSS filter function list (simplified subset).
#[derive(Debug, Clone, PartialEq)]
pub enum FilterFunction {
    Blur(f32),
    Brightness(f32),
    Contrast(f32),
    Grayscale(f32),
    Opacity(f32),
    Saturate(f32),
    Sepia(f32),
    HueRotate(f32),
    Invert(f32),
    DropShadow {
        offset_x: f32,
        offset_y: f32,
        blur: f32,
        color: Color,
    },
}

/// CSS `object-fit` property values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObjectFit {
    #[default]
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

/// CSS `clip-path` shapes per CSS Masking Module Level 1.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ClipPath {
    #[default]
    None,
    Circle {
        radius: Length,
        center_x: Length,
        center_y: Length,
    },
    Ellipse {
        radius_x: Length,
        radius_y: Length,
        center_x: Length,
        center_y: Length,
    },
    Inset {
        top: Length,
        right: Length,
        bottom: Length,
        left: Length,
        round: Option<[Length; 4]>,
    },
    Polygon(Vec<(Length, Length)>),
    Url(String),
}

/// CSS `mask-mode` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MaskMode {
    #[default]
    MatchSource,
    Alpha,
    Luminance,
}

/// CSS 2.1 `clip` property per CSS 2.1 § 11.1.2.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ClipRect {
    #[default]
    Auto,
    Rect {
        top: Length,
        right: Length,
        bottom: Length,
        left: Length,
    },
}

impl MaskMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "alpha" => Some(Self::Alpha),
            "luminance" => Some(Self::Luminance),
            "match-source" => Some(Self::MatchSource),
            _ => None,
        }
    }
}

/// CSS Borders Level 4 `corner-shape` property values.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum CornerShape {
    #[default]
    Round,
    Squircle,
    Bevel,
    Scoop,
    Notch,
    Superellipse(f32),
}

impl CornerShape {
    /// Parses a CSS `<corner-shape-value>` (`round | squircle | bevel | scoop | notch | superellipse(K)`).
    pub fn parse(s: &str) -> Option<Self> {
        let lower = s.trim().to_ascii_lowercase();
        match lower.as_str() {
            "round" => Some(Self::Round),
            "squircle" => Some(Self::Squircle),
            "bevel" => Some(Self::Bevel),
            "scoop" => Some(Self::Scoop),
            "notch" => Some(Self::Notch),
            _ => {
                let inner = lower
                    .strip_prefix("superellipse(")
                    .and_then(|rest| rest.strip_suffix(')'))?
                    .trim();
                let k = match inner {
                    "infinity" => f32::INFINITY,
                    "-infinity" => f32::NEG_INFINITY,
                    _ => inner.parse::<f32>().ok()?,
                };
                if k.is_nan() {
                    return None;
                }
                Some(Self::Superellipse(k))
            }
        }
    }

    /// Returns the superellipse exponent `p = 2^K` for `|x|^p + |y|^p <= 1`.
    /// `0.0` indicates `notch` (`min(x, y) <= 0`), `f32::INFINITY` indicates a sharp square corner.
    pub fn exponent(self) -> f32 {
        match self {
            Self::Round => 2.0,
            Self::Squircle => 4.0,
            Self::Bevel => 1.0,
            Self::Scoop => 0.5,
            Self::Notch => 0.0,
            Self::Superellipse(k) => {
                if k.is_infinite() && k.is_sign_negative() {
                    0.0
                } else if k.is_infinite() {
                    f32::INFINITY
                } else {
                    2.0_f32.powf(k)
                }
            }
        }
    }

    pub fn to_css_string(self) -> String {
        match self {
            Self::Round => "round".to_string(),
            Self::Squircle => "squircle".to_string(),
            Self::Bevel => "bevel".to_string(),
            Self::Scoop => "scoop".to_string(),
            Self::Notch => "notch".to_string(),
            Self::Superellipse(k) => {
                if k.is_infinite() && k.is_sign_negative() {
                    "superellipse(-infinity)".to_string()
                } else if k.is_infinite() {
                    "superellipse(infinity)".to_string()
                } else {
                    format!("superellipse({k})")
                }
            }
        }
    }
}

/// CSS reference geometry box used by `border-shape`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GeometryBox {
    #[default]
    HalfBorderBox,
    BorderBox,
    PaddingBox,
    ContentBox,
    MarginBox,
}

impl GeometryBox {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "half-border-box" => Some(Self::HalfBorderBox),
            "border-box" => Some(Self::BorderBox),
            "padding-box" => Some(Self::PaddingBox),
            "content-box" => Some(Self::ContentBox),
            "margin-box" => Some(Self::MarginBox),
            _ => None,
        }
    }

    pub fn to_css_string(self) -> &'static str {
        match self {
            Self::HalfBorderBox => "half-border-box",
            Self::BorderBox => "border-box",
            Self::PaddingBox => "padding-box",
            Self::ContentBox => "content-box",
            Self::MarginBox => "margin-box",
        }
    }
}

/// CSS Borders Level 4 `border-shape` property value.
#[derive(Debug, Clone, PartialEq)]
pub struct BorderShape {
    pub outer: ClipPath,
    pub outer_box: GeometryBox,
    pub inner: Option<ClipPath>,
    pub inner_box: GeometryBox,
}

impl BorderShape {
    pub fn to_css_string(&self) -> String {
        let shape_str = |s: &ClipPath| format!("{s:?}");
        match &self.inner {
            None => format!(
                "{} {}",
                shape_str(&self.outer),
                self.outer_box.to_css_string()
            ),
            Some(inner) => format!(
                "{} {} {} {}",
                shape_str(&self.outer),
                self.outer_box.to_css_string(),
                shape_str(inner),
                self.inner_box.to_css_string()
            ),
        }
    }
}

/// CSS Backgrounds & Borders Level 3/4 `box-decoration-break`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoxDecorationBreak {
    #[default]
    Slice,
    Clone,
}

impl BoxDecorationBreak {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "slice" => Some(Self::Slice),
            "clone" => Some(Self::Clone),
            _ => None,
        }
    }

    pub fn to_css_string(self) -> &'static str {
        match self {
            Self::Slice => "slice",
            Self::Clone => "clone",
        }
    }
}
