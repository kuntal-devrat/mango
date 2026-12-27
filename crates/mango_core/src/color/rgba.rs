//! 32-bit RGBA Color type with hex parsing, luminance, and contrast calculations.

use std::fmt;
use std::str::FromStr;

/// Precomputed WCAG 2.1 sRGB relative luminance lookup table for 8-bit channel values 0..=255.
/// Eliminates transcendental `powf(2.4)` calls for blazingly fast luminance and contrast computation.
#[allow(clippy::excessive_precision)]
const LUM_TABLE: [f32; 256] = [
    0.0000000f32,
    0.0003035f32,
    0.0006071f32,
    0.0009106f32,
    0.0012141f32,
    0.0015176f32,
    0.0018212f32,
    0.0021247f32,
    0.0024282f32,
    0.0027317f32,
    0.0030353f32,
    0.0033465f32,
    0.0036765f32,
    0.0040247f32,
    0.0043914f32,
    0.0047770f32,
    0.0051815f32,
    0.0056054f32,
    0.0060488f32,
    0.0065121f32,
    0.0069954f32,
    0.0074990f32,
    0.0080232f32,
    0.0085681f32,
    0.0091341f32,
    0.0097212f32,
    0.0103298f32,
    0.0109601f32,
    0.0116122f32,
    0.0122865f32,
    0.0129830f32,
    0.0137021f32,
    0.0144438f32,
    0.0152085f32,
    0.0159963f32,
    0.0168074f32,
    0.0176420f32,
    0.0185002f32,
    0.0193824f32,
    0.0202886f32,
    0.0212190f32,
    0.0221739f32,
    0.0231534f32,
    0.0241576f32,
    0.0251869f32,
    0.0262412f32,
    0.0273209f32,
    0.0284260f32,
    0.0295568f32,
    0.0307134f32,
    0.0318960f32,
    0.0331048f32,
    0.0343398f32,
    0.0356013f32,
    0.0368895f32,
    0.0382044f32,
    0.0395462f32,
    0.0409152f32,
    0.0423114f32,
    0.0437350f32,
    0.0451862f32,
    0.0466651f32,
    0.0481718f32,
    0.0497066f32,
    0.0512695f32,
    0.0528606f32,
    0.0544803f32,
    0.0561285f32,
    0.0578054f32,
    0.0595112f32,
    0.0612461f32,
    0.0630100f32,
    0.0648033f32,
    0.0666259f32,
    0.0684782f32,
    0.0703601f32,
    0.0722719f32,
    0.0742136f32,
    0.0761854f32,
    0.0781874f32,
    0.0802198f32,
    0.0822827f32,
    0.0843762f32,
    0.0865005f32,
    0.0886556f32,
    0.0908417f32,
    0.0930590f32,
    0.0953075f32,
    0.0975873f32,
    0.0998987f32,
    0.1022417f32,
    0.1046165f32,
    0.1070231f32,
    0.1094617f32,
    0.1119324f32,
    0.1144354f32,
    0.1169707f32,
    0.1195384f32,
    0.1221388f32,
    0.1247718f32,
    0.1274377f32,
    0.1301365f32,
    0.1328683f32,
    0.1356333f32,
    0.1384316f32,
    0.1412633f32,
    0.1441285f32,
    0.1470273f32,
    0.1499598f32,
    0.1529262f32,
    0.1559265f32,
    0.1589608f32,
    0.1620294f32,
    0.1651322f32,
    0.1682694f32,
    0.1714411f32,
    0.1746474f32,
    0.1778884f32,
    0.1811642f32,
    0.1844750f32,
    0.1878208f32,
    0.1912017f32,
    0.1946178f32,
    0.1980693f32,
    0.2015563f32,
    0.2050787f32,
    0.2086369f32,
    0.2122308f32,
    0.2158605f32,
    0.2195262f32,
    0.2232280f32,
    0.2269659f32,
    0.2307400f32,
    0.2345506f32,
    0.2383976f32,
    0.2422811f32,
    0.2462013f32,
    0.2501583f32,
    0.2541521f32,
    0.2581829f32,
    0.2622507f32,
    0.2663556f32,
    0.2704978f32,
    0.2746773f32,
    0.2788943f32,
    0.2831487f32,
    0.2874408f32,
    0.2917706f32,
    0.2961383f32,
    0.3005438f32,
    0.3049873f32,
    0.3094689f32,
    0.3139887f32,
    0.3185468f32,
    0.3231432f32,
    0.3277781f32,
    0.3324515f32,
    0.3371636f32,
    0.3419144f32,
    0.3467041f32,
    0.3515326f32,
    0.3564001f32,
    0.3613068f32,
    0.3662526f32,
    0.3712377f32,
    0.3762621f32,
    0.3813260f32,
    0.3864294f32,
    0.3915725f32,
    0.3967552f32,
    0.4019778f32,
    0.4072402f32,
    0.4125426f32,
    0.4178851f32,
    0.4232677f32,
    0.4286905f32,
    0.4341536f32,
    0.4396572f32,
    0.4452012f32,
    0.4507858f32,
    0.4564110f32,
    0.4620770f32,
    0.4677838f32,
    0.4735315f32,
    0.4793202f32,
    0.4851499f32,
    0.4910208f32,
    0.4969330f32,
    0.5028865f32,
    0.5088813f32,
    0.5149177f32,
    0.5209956f32,
    0.5271151f32,
    0.5332764f32,
    0.5394795f32,
    0.5457245f32,
    0.5520114f32,
    0.5583404f32,
    0.5647115f32,
    0.5711248f32,
    0.5775804f32,
    0.5840784f32,
    0.5906188f32,
    0.5972018f32,
    0.6038273f32,
    0.6104956f32,
    0.6172066f32,
    0.6239604f32,
    0.6307571f32,
    0.6375969f32,
    0.6444797f32,
    0.6514056f32,
    0.6583748f32,
    0.6653873f32,
    0.6724432f32,
    0.6795425f32,
    0.6866853f32,
    0.6938718f32,
    0.7011019f32,
    0.7083758f32,
    0.7156935f32,
    0.7230551f32,
    0.7304607f32,
    0.7379104f32,
    0.7454042f32,
    0.7529422f32,
    0.7605245f32,
    0.7681511f32,
    0.7758222f32,
    0.7835378f32,
    0.7912979f32,
    0.7991027f32,
    0.8069523f32,
    0.8148466f32,
    0.8227858f32,
    0.8307699f32,
    0.8387990f32,
    0.8468732f32,
    0.8549926f32,
    0.8631572f32,
    0.8713671f32,
    0.8796224f32,
    0.8879231f32,
    0.8962694f32,
    0.9046612f32,
    0.9130987f32,
    0.9215819f32,
    0.9301109f32,
    0.9386857f32,
    0.9473065f32,
    0.9559734f32,
    0.9646862f32,
    0.9734453f32,
    0.9822506f32,
    0.9911021f32,
    1.0000000f32,
];

#[inline]
const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// An RGBA color with 8 bits per channel.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Color {
    /// Red channel (0–255).
    pub r: u8,
    /// Green channel (0–255).
    pub g: u8,
    /// Blue channel (0–255).
    pub b: u8,
    /// Alpha channel (0 = transparent, 255 = opaque).
    pub a: u8,
    /// True when this color came from a CSS Color 4/5 function (`color-mix()`
    /// or relative color syntax) and computed-style serialization should use
    /// `color(srgb ...)` instead of the legacy `rgb()` form.
    #[serde(default)]
    pub wide: bool,
    /// Thread-safe interner ID for modern CSS Color 4 & 5 computed values
    /// (e.g. `none` keywords, unclipped wide-gamut, Lab/Lch/Oklab/Oklch).
    /// When non-zero, computed style serialization retrieves the canonical string.
    #[serde(default)]
    pub custom_id: u32,
}

impl PartialEq for Color {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.r == other.r && self.g == other.g && self.b == other.b && self.a == other.a
    }
}

impl Eq for Color {}

impl std::hash::Hash for Color {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.r.hash(state);
        self.g.hash(state);
        self.b.hash(state);
        self.a.hash(state);
    }
}

impl Color {
    /// Opaque black `(0, 0, 0, 255)`.
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    /// Opaque white `(255, 255, 255, 255)`.
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    /// Opaque red `(255, 0, 0, 255)`.
    pub const RED: Color = Color::rgb(255, 0, 0);
    /// Opaque green `(0, 128, 0, 255)` — CSS "green".
    pub const GREEN: Color = Color::rgb(0, 128, 0);
    /// Opaque blue `(0, 0, 255, 255)`.
    pub const BLUE: Color = Color::rgb(0, 0, 255);
    /// Fully transparent black `(0, 0, 0, 0)`.
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0);

    /// Mango brand orange.
    pub const MANGO_ORANGE: Color = Color::rgb(255, 161, 54);
    /// Mango brand dark background.
    pub const MANGO_DARK: Color = Color::rgb(30, 30, 30);
    /// Mango brand light background.
    pub const MANGO_LIGHT: Color = Color::rgb(245, 245, 240);

    /// Creates an opaque color from RGB channels.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r,
            g,
            b,
            a: 255,
            wide: false,
            custom_id: 0,
        }
    }

    /// Resolves a CSS Color Level 4 named color in O(1) time without allocations.
    #[inline]
    pub fn from_named(name: &str) -> Option<Self> {
        super::named::named_color(name)
    }

    /// Creates a color from RGBA channels.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r,
            g,
            b,
            a,
            wide: false,
            custom_id: 0,
        }
    }

    /// Marks this color as originating from a wide/Color-4 color function.
    #[inline]
    pub const fn with_wide(mut self, wide: bool) -> Self {
        self.wide = wide;
        self
    }

    /// Associates this color with an interned canonical CSS Color 4/5 computed string ID.
    #[inline]
    pub const fn with_custom_id(mut self, custom_id: u32) -> Self {
        self.custom_id = custom_id;
        self
    }

    /// Creates a color from a 24-bit hex value (e.g., `0xFF9933`), with alpha set to 255.
    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as u8,
            g: ((hex >> 8) & 0xFF) as u8,
            b: (hex & 0xFF) as u8,
            a: 255,
            wide: false,
            custom_id: 0,
        }
    }

    /// Creates an opaque color from a 24-bit integer `0x00RRGGBB`. Alias for [`from_hex`](Self::from_hex).
    #[inline]
    pub const fn from_rgb_u32(val: u32) -> Self {
        Self::from_hex(val)
    }

    /// Creates a color from a 32-bit packed integer `0xAARRGGBB`.
    #[inline]
    pub const fn from_argb_u32(val: u32) -> Self {
        Self {
            a: ((val >> 24) & 0xFF) as u8,
            r: ((val >> 16) & 0xFF) as u8,
            g: ((val >> 8) & 0xFF) as u8,
            b: (val & 0xFF) as u8,
            wide: false,
            custom_id: 0,
        }
    }

    /// Creates a color from a 32-bit packed integer `0xRRGGBBAA`.
    #[inline]
    pub const fn from_rgba_u32(val: u32) -> Self {
        Self {
            r: ((val >> 24) & 0xFF) as u8,
            g: ((val >> 16) & 0xFF) as u8,
            b: ((val >> 8) & 0xFF) as u8,
            a: (val & 0xFF) as u8,
            wide: false,
            custom_id: 0,
        }
    }

    /// Packs into a `u32` as `0xAARRGGBB` (suitable for framebuffer pixels).
    #[inline]
    pub fn to_argb_u32(self) -> u32 {
        (self.a as u32) << 24 | (self.r as u32) << 16 | (self.g as u32) << 8 | (self.b as u32)
    }

    /// Packs into a `u32` as `0x00RRGGBB` (suitable for softbuffer).
    #[inline]
    pub fn to_rgb_u32(self) -> u32 {
        (self.r as u32) << 16 | (self.g as u32) << 8 | (self.b as u32)
    }

    /// Packs into a `u32` as `0xRRGGBBAA`.
    #[inline]
    pub fn to_rgba_u32(self) -> u32 {
        (self.r as u32) << 24 | (self.g as u32) << 16 | (self.b as u32) << 8 | (self.a as u32)
    }

    /// Returns color components as an RGBA byte array `[r, g, b, a]`.
    #[inline]
    pub fn to_rgba_bytes(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// Returns color components as a BGRA byte array `[b, g, r, a]` (common framebuffer layout).
    #[inline]
    pub fn to_bgra_bytes(self) -> [u8; 4] {
        [self.b, self.g, self.r, self.a]
    }

    /// Returns color components as an ARGB byte array `[a, r, g, b]`.
    #[inline]
    pub fn to_argb_bytes(self) -> [u8; 4] {
        [self.a, self.r, self.g, self.b]
    }

    /// Returns RGB color components as a 3-byte array `[r, g, b]`.
    #[inline]
    pub fn to_rgb_bytes(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    /// Creates a color from an RGBA byte array `[r, g, b, a]`.
    #[inline]
    pub const fn from_rgba_bytes(bytes: [u8; 4]) -> Self {
        Self {
            r: bytes[0],
            g: bytes[1],
            b: bytes[2],
            a: bytes[3],
            wide: false,
            custom_id: 0,
        }
    }

    /// Creates a color from a BGRA byte array `[b, g, r, a]`.
    #[inline]
    pub const fn from_bgra_bytes(bytes: [u8; 4]) -> Self {
        Self {
            r: bytes[2],
            g: bytes[1],
            b: bytes[0],
            a: bytes[3],
            wide: false,
            custom_id: 0,
        }
    }

    /// Creates a color from an ARGB byte array `[a, r, g, b]`.
    #[inline]
    pub const fn from_argb_bytes(bytes: [u8; 4]) -> Self {
        Self {
            a: bytes[0],
            r: bytes[1],
            g: bytes[2],
            b: bytes[3],
            wide: false,
            custom_id: 0,
        }
    }

    /// Creates an opaque color from an RGB byte array `[r, g, b]`.
    #[inline]
    pub const fn from_rgb_bytes(bytes: [u8; 3]) -> Self {
        Self {
            r: bytes[0],
            g: bytes[1],
            b: bytes[2],
            a: 255,
            wide: false,
            custom_id: 0,
        }
    }

    /// Returns color channels as normalized floats `[r, g, b, a]` in range `0.0..=1.0`.
    #[inline]
    pub fn to_rgba_f32(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    /// Creates a color from normalized floating point channels `0.0..=1.0`.
    #[inline]
    pub fn from_rgba_f32(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            r: (r.clamp(0.0, 1.0) * 255.0).round() as u8,
            g: (g.clamp(0.0, 1.0) * 255.0).round() as u8,
            b: (b.clamp(0.0, 1.0) * 255.0).round() as u8,
            a: (a.clamp(0.0, 1.0) * 255.0).round() as u8,
            wide: false,
            custom_id: 0,
        }
    }

    /// Returns the premultiplied version of this color, where RGB channels are pre-scaled by alpha.
    #[inline]
    pub const fn to_premultiplied(self) -> Self {
        if self.a == 255 {
            self
        } else if self.a == 0 {
            Color::TRANSPARENT
        } else {
            let a = self.a as u16;
            let r = ((self.r as u16 * a + 127) / 255) as u8;
            let g = ((self.g as u16 * a + 127) / 255) as u8;
            let b = ((self.b as u16 * a + 127) / 255) as u8;
            Color {
                r,
                g,
                b,
                a: self.a,
                wide: false,
                custom_id: 0,
            }
        }
    }

    /// Performs Porter-Duff Source Over compositing of `self` onto `background`.
    pub fn blend_over(self, background: Color) -> Color {
        if self.a == 255 {
            return self;
        }
        if self.a == 0 {
            return background;
        }
        if background.a == 0 {
            return self;
        }

        let sa = self.a as u32;
        let da = background.a as u32;
        let inv_sa = 255 - sa;

        let out_a = sa + (da * inv_sa + 127) / 255;
        if out_a == 0 {
            return Color::TRANSPARENT;
        }

        let out_r =
            ((self.r as u32 * sa + background.r as u32 * da * inv_sa / 255) + out_a / 2) / out_a;
        let out_g =
            ((self.g as u32 * sa + background.g as u32 * da * inv_sa / 255) + out_a / 2) / out_a;
        let out_b =
            ((self.b as u32 * sa + background.b as u32 * da * inv_sa / 255) + out_a / 2) / out_a;

        Color::rgba(out_r as u8, out_g as u8, out_b as u8, out_a as u8)
    }

    /// Returns a copy of this color with the specified alpha channel.
    #[inline]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a,
            wide: self.wide,
            custom_id: self.custom_id,
        }
    }

    /// Returns a copy of this color with alpha scaled by a normalized float `0.0..=1.0`.
    #[inline]
    pub fn with_alpha_f32(self, alpha: f32) -> Self {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.with_alpha(a)
    }

    /// Returns the alpha channel normalized as a float between `0.0` and `1.0`.
    #[inline]
    pub fn alpha_f32(self) -> f32 {
        self.a as f32 / 255.0
    }

    /// Returns `true` if the color is fully opaque (`a == 255`).
    #[inline]
    pub fn is_opaque(&self) -> bool {
        self.a == 255
    }

    /// Returns `true` if the color is fully transparent (`a == 0`).
    #[inline]
    pub fn is_transparent(&self) -> bool {
        self.a == 0
    }

    /// Linearly interpolates between `self` and `other` by parameter `t`.
    pub fn lerp(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let r = (self.r as f32 + (other.r as f32 - self.r as f32) * t).round() as u8;
        let g = (self.g as f32 + (other.g as f32 - self.g as f32) * t).round() as u8;
        let b = (self.b as f32 + (other.b as f32 - self.b as f32) * t).round() as u8;
        let a = (self.a as f32 + (other.a as f32 - self.a as f32) * t).round() as u8;
        Color::rgba(r, g, b, a)
    }

    /// Computes the relative luminance per WCAG 2.1 (normalized `0.0..=1.0`).
    ///
    /// Evaluates via a precomputed sRGB table with 0 transcendental `powf` calls.
    #[inline]
    pub fn luminance(&self) -> f32 {
        0.2126 * LUM_TABLE[self.r as usize]
            + 0.7152 * LUM_TABLE[self.g as usize]
            + 0.0722 * LUM_TABLE[self.b as usize]
    }

    /// Computes the WCAG 2.1 contrast ratio between two colors (ranging from `1.0` to `21.0`).
    #[inline]
    pub fn contrast_ratio(&self, other: Color) -> f32 {
        let l1 = self.luminance();
        let l2 = other.luminance();
        let (bright, dark) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (bright + 0.05) / (dark + 0.05)
    }

    /// Parses a CSS-style hex color string like `"#FF9933"` or `"#F93"`.
    ///
    /// Safely handles UTF-8 input, leading/trailing whitespace, and returns `None` for invalid strings.
    /// Supports 3-char (`#RGB`), 4-char (`#RGBA`), 6-char (`#RRGGBB`), and 8-char (`#RRGGBBAA`) forms.
    pub fn from_hex_str(s: &str) -> Option<Self> {
        let bytes = s.trim().as_bytes();
        let bytes = if let Some(stripped) = bytes.strip_prefix(b"#") {
            stripped
        } else {
            bytes
        };

        match bytes.len() {
            3 => {
                let r = hex_val(bytes[0])?;
                let g = hex_val(bytes[1])?;
                let b = hex_val(bytes[2])?;
                Some(Self::rgb(r << 4 | r, g << 4 | g, b << 4 | b))
            }
            4 => {
                let r = hex_val(bytes[0])?;
                let g = hex_val(bytes[1])?;
                let b = hex_val(bytes[2])?;
                let a = hex_val(bytes[3])?;
                Some(Self::rgba(r << 4 | r, g << 4 | g, b << 4 | b, a << 4 | a))
            }
            6 => {
                let r = (hex_val(bytes[0])? << 4) | hex_val(bytes[1])?;
                let g = (hex_val(bytes[2])? << 4) | hex_val(bytes[3])?;
                let b = (hex_val(bytes[4])? << 4) | hex_val(bytes[5])?;
                Some(Self::rgb(r, g, b))
            }
            8 => {
                let r = (hex_val(bytes[0])? << 4) | hex_val(bytes[1])?;
                let g = (hex_val(bytes[2])? << 4) | hex_val(bytes[3])?;
                let b = (hex_val(bytes[4])? << 4) | hex_val(bytes[5])?;
                let a = (hex_val(bytes[6])? << 4) | hex_val(bytes[7])?;
                Some(Self::rgba(r, g, b, a))
            }
            _ => None,
        }
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::BLACK
    }
}

impl From<u32> for Color {
    /// Converts from a `0xRRGGBB` value (alpha defaults to 255).
    fn from(hex: u32) -> Self {
        Self::from_hex(hex)
    }
}

impl From<Color> for u32 {
    /// Converts to `0xAARRGGBB` format.
    fn from(c: Color) -> u32 {
        c.to_argb_u32()
    }
}

impl FromStr for Color {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_hex_str(s).ok_or("invalid hex color string")
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            write!(
                f,
                "#{:02X}{:02X}{:02X}{:02X}",
                self.r, self.g, self.b, self.a
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_hex_and_bytes() {
        let c = Color::from_hex(0xFF9933);
        assert_eq!(c.r, 255);
        assert_eq!(c.g, 153);
        assert_eq!(c.b, 51);
        assert_eq!(c.a, 255);
        assert_eq!(c.to_rgba_bytes(), [255, 153, 51, 255]);
        assert_eq!(c.to_bgra_bytes(), [51, 153, 255, 255]);
        assert_eq!(Color::from_rgba_bytes([255, 153, 51, 255]), c);
        assert_eq!(Color::from_argb_u32(0xFFFF9933), c);
        assert_eq!(Color::from_rgba_u32(0xFF9933FF), c);
        assert_eq!(c.to_rgba_u32(), 0xFF9933FF);
    }

    #[test]
    fn test_color_lerp_and_alpha() {
        let black = Color::BLACK;
        let white = Color::WHITE;
        let mid = black.lerp(white, 0.5);
        assert_eq!(mid, Color::rgb(128, 128, 128));

        let half = white.with_alpha(128);
        assert_eq!(half.a, 128);
        assert!(!half.is_opaque());
        assert!(!half.is_transparent());

        let transparent = white.with_alpha(0);
        assert!(transparent.is_transparent());
    }

    #[test]
    fn test_color_from_hex_str() {
        assert_eq!(
            Color::from_hex_str("#FF9933"),
            Some(Color::rgb(255, 153, 51))
        );
        assert_eq!(Color::from_hex_str("#FFF"), Some(Color::WHITE));
        assert_eq!(
            Color::from_hex_str("#FF993380"),
            Some(Color::rgba(255, 153, 51, 128))
        );
        assert_eq!(
            Color::from_hex_str("#F938"),
            Some(Color::rgba(255, 153, 51, 136))
        );
        assert_eq!(
            Color::from_hex_str("  FF9933  "),
            Some(Color::rgb(255, 153, 51))
        );
        assert_eq!(Color::from_hex_str("#ZZZZZZ"), None);
        assert_eq!(Color::from_hex_str("#12"), None);
        // Multi-byte UTF-8 test: must NOT panic
        assert_eq!(Color::from_hex_str("€"), None);
        assert_eq!(Color::from_hex_str("#€€"), None);
        assert_eq!(Color::from_hex_str("🦀"), None);
    }

    #[test]
    fn test_color_luminance_and_contrast() {
        assert_eq!(Color::WHITE.luminance(), 1.0);
        assert_eq!(Color::BLACK.luminance(), 0.0);
        let ratio = Color::BLACK.contrast_ratio(Color::WHITE);
        assert!((ratio - 21.0).abs() < 0.01);
    }

    #[test]
    fn test_color_blend_and_premultiplied() {
        let fg = Color::rgba(255, 0, 0, 128);
        let bg = Color::WHITE;
        let blended = fg.blend_over(bg);
        assert!(blended.r > 200 && blended.g < 200 && blended.b < 200);

        let premul = Color::rgba(200, 100, 50, 128).to_premultiplied();
        assert_eq!(premul.a, 128);
        assert_eq!(premul.r, 100);

        let parsed: Color = "#FF5500".parse().unwrap();
        assert_eq!(parsed, Color::rgb(255, 85, 0));

        let floats = parsed.to_rgba_f32();
        assert_eq!(
            Color::from_rgba_f32(floats[0], floats[1], floats[2], floats[3]),
            parsed
        );

        let json = serde_json::to_string(&parsed).unwrap();
        let de: Color = serde_json::from_str(&json).unwrap();
        assert_eq!(de, parsed);
    }

    #[test]
    fn test_color_eq_transitivity_and_hash() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let a = Color::rgb(10, 20, 30).with_custom_id(1);
        let b = Color::rgb(10, 20, 30);
        let c = Color::rgb(10, 20, 30).with_custom_id(2);
        assert_eq!(a, b);
        assert_eq!(b, c);
        assert_eq!(a, c);

        let hash_of = |col: &Color| {
            let mut h = DefaultHasher::new();
            col.hash(&mut h);
            h.finish()
        };
        assert_eq!(hash_of(&a), hash_of(&c));
    }
}
