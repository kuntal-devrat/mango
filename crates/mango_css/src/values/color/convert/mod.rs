//! CSS Color 4 & 5 color conversion, interpolation, and formatting.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    Srgb,
    SrgbLinear,
    DisplayP3,
    DisplayP3Linear,
    A98Rgb,
    ProphotoRgb,
    Rec2020,
    XyzD50,
    XyzD65,
    Lab,
    Oklab,
    Lch,
    Oklch,
    Hsl,
    Hwb,
}

impl ColorSpace {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "srgb" => Some(Self::Srgb),
            "srgb-linear" => Some(Self::SrgbLinear),
            "display-p3" => Some(Self::DisplayP3),
            "display-p3-linear" => Some(Self::DisplayP3Linear),
            "a98-rgb" => Some(Self::A98Rgb),
            "prophoto-rgb" => Some(Self::ProphotoRgb),
            "rec2020" => Some(Self::Rec2020),
            "xyz" | "xyz-d65" => Some(Self::XyzD65),
            "xyz-d50" => Some(Self::XyzD50),
            "lab" => Some(Self::Lab),
            "oklab" => Some(Self::Oklab),
            "lch" => Some(Self::Lch),
            "oklch" => Some(Self::Oklch),
            "hsl" => Some(Self::Hsl),
            "hwb" => Some(Self::Hwb),
            _ => None,
        }
    }

    pub fn is_polar(&self) -> bool {
        matches!(self, Self::Lch | Self::Oklch | Self::Hsl | Self::Hwb)
    }

    pub fn is_legacy(&self) -> bool {
        matches!(self, Self::Srgb | Self::Hsl | Self::Hwb)
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Srgb => "srgb",
            Self::SrgbLinear => "srgb-linear",
            Self::DisplayP3 => "display-p3",
            Self::DisplayP3Linear => "display-p3-linear",
            Self::A98Rgb => "a98-rgb",
            Self::ProphotoRgb => "prophoto-rgb",
            Self::Rec2020 => "rec2020",
            Self::XyzD65 => "xyz-d65",
            Self::XyzD50 => "xyz-d50",
            Self::Lab => "lab",
            Self::Oklab => "oklab",
            Self::Lch => "lch",
            Self::Oklch => "oklch",
            Self::Hsl => "hsl",
            Self::Hwb => "hwb",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ColorVal {
    pub space: ColorSpace,
    pub c1: f32,    // NaN represents none
    pub c2: f32,    // NaN represents none
    pub c3: f32,    // NaN represents none
    pub alpha: f32, // NaN represents none
}

impl ColorVal {
    pub fn new(space: ColorSpace, c1: f32, c2: f32, c3: f32, alpha: f32) -> Self {
        let alpha = if alpha.is_nan() {
            alpha
        } else {
            alpha.clamp(0.0, 1.0)
        };
        Self {
            space,
            c1,
            c2,
            c3,
            alpha,
        }
    }

    pub fn has_none(&self) -> bool {
        self.c1.is_nan() || self.c2.is_nan() || self.c3.is_nan() || self.alpha.is_nan()
    }

    pub fn has_none_channels(&self) -> bool {
        self.c1.is_nan() || self.c2.is_nan() || self.c3.is_nan()
    }
}

// ---------------------------------------------------------------------------
// Standard Transfer & Conversion Math (f64 precision)
// ---------------------------------------------------------------------------

#[inline]
pub(super) fn srgb_to_linear(c: f64) -> f64 {
    let abs_c = c.abs();
    if abs_c <= 0.04045 {
        c / 12.92
    } else {
        c.signum() * ((abs_c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
pub(super) fn linear_to_srgb(c: f64) -> f64 {
    let abs_c = c.abs();
    if abs_c <= 0.0031308 {
        12.92 * c
    } else {
        c.signum() * (1.055 * abs_c.powf(1.0 / 2.4) - 0.055)
    }
}

#[inline]
pub(super) fn linear_srgb_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let x = (506752.0 / 1228815.0) * r + (87881.0 / 245763.0) * g + (12673.0 / 70218.0) * b;
    let y = (87098.0 / 409605.0) * r + (175762.0 / 245763.0) * g + (12673.0 / 175545.0) * b;
    let z = (7918.0 / 409605.0) * r + (87881.0 / 737289.0) * g + (1001167.0 / 1053270.0) * b;
    (x, y, z)
}

#[inline]
pub(super) fn xyz_d65_to_linear_srgb(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let r = 3.2409699419045226 * x - 1.537383177570094 * y - 0.4986107602930034 * z;
    let g = -0.9692436362808796 * x + 1.8759675015077202 * y + 0.04155505740717559 * z;
    let b = 0.05563007969699366 * x - 0.20397695888897652 * y + 1.0569715142428786 * z;
    (r, g, b)
}

#[inline]
pub(super) fn xyz_d65_to_xyz_d50(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let x50 = 1.0479297925449969 * x + 0.022946870601609652 * y - 0.05019226628920524 * z;
    let y50 = 0.02962780877005599 * x + 0.9904344267538799 * y - 0.017073799063418826 * z;
    let z50 = -0.009243040646204504 * x + 0.015055191490298152 * y + 0.7518742814281371 * z;
    (x50, y50, z50)
}

#[inline]
pub(super) fn xyz_d50_to_xyz_d65(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let x65 = 0.9554734214880750 * x - 0.0230984549487646 * y + 0.0632592432005707 * z;
    let y65 = -0.0283697093338639 * x + 1.0099953980813041 * y + 0.0210414411919173 * z;
    let z65 = 0.0123140148644820 * x - 0.0205076492988990 * y + 1.3303659262421239 * z;
    (x65, y65, z65)
}

#[inline]
pub(super) fn xyz_d50_to_lab(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    const XN: f64 = 0.3457 / 0.3585;
    const YN: f64 = 1.00000;
    const ZN: f64 = (1.0 - 0.3457 - 0.3585) / 0.3585;
    const E: f64 = 216.0 / 24389.0;
    const K: f64 = 24389.0 / 27.0;

    let f = |val: f64| {
        if val > E {
            val.cbrt()
        } else {
            (K * val + 16.0) / 116.0
        }
    };

    let fx = f(x / XN);
    let fy = f(y / YN);
    let fz = f(z / ZN);

    let l = 116.0 * fy - 16.0;
    let a = 500.0 * (fx - fy);
    let b = 200.0 * (fy - fz);
    (l, a, b)
}

#[inline]
pub(super) fn lab_to_xyz_d50(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    const XN: f64 = 0.3457 / 0.3585;
    const YN: f64 = 1.00000;
    const ZN: f64 = (1.0 - 0.3457 - 0.3585) / 0.3585;
    const E: f64 = 216.0 / 24389.0;
    const K: f64 = 24389.0 / 27.0;

    let fy = (l + 16.0) / 116.0;
    let fx = a / 500.0 + fy;
    let fz = fy - b / 200.0;

    let f_inv = |f_val: f64| {
        let f3 = f_val * f_val * f_val;
        if f3 > E {
            f3
        } else {
            (116.0 * f_val - 16.0) / K
        }
    };

    let x = XN * f_inv(fx);
    let y = YN
        * (if l > K * E {
            ((l + 16.0) / 116.0).powi(3)
        } else {
            l / K
        });
    let z = ZN * f_inv(fz);
    (x, y, z)
}

#[inline]
pub(super) fn xyz_d65_to_oklab(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let l_ = 0.8190224379967030 * x + 0.3619062600528904 * y - 0.1288737815209879 * z;
    let m_ = 0.0329836539323885 * x + 0.9292868615863434 * y + 0.0361446663506424 * z;
    let s_ = 0.0481771893596242 * x + 0.2642395317527308 * y + 0.6335478284694309 * z;

    let l = l_.cbrt();
    let m = m_.cbrt();
    let s = s_.cbrt();

    let l_out = 0.2104542683093140 * l + 0.7936177747023054 * m - 0.0040720430116193 * s;
    let a_out = 1.9779985324311684 * l - 2.4285922420485799 * m + 0.4505937096174110 * s;
    let b_out = 0.0259040424655478 * l + 0.7827717124575296 * m - 0.8086757549230774 * s;
    (l_out, a_out, b_out)
}

#[inline]
pub(super) fn oklab_to_xyz_d65(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let l_ = l + 0.3963377773761749 * a + 0.2158037573099136 * b;
    let m_ = l - 0.1055613458156586 * a - 0.0638541728258133 * b;
    let s_ = l - 0.0894841775298119 * a - 1.2914855480194092 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let x = 1.2268798758459243 * l3 - 0.5578149944602171 * m3 + 0.2813910456659647 * s3;
    let y = -0.0405757452148008 * l3 + 1.1122868032803170 * m3 - 0.0717110580655164 * s3;
    let z = -0.0763729366746601 * l3 - 0.4214933324022432 * m3 + 1.5869240198367816 * s3;
    (x, y, z)
}

#[inline]
pub(super) fn xyz_d65_to_display_p3(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let (r_lin, g_lin, b_lin) = xyz_d65_to_display_p3_linear(x, y, z);
    (
        linear_to_srgb(r_lin),
        linear_to_srgb(g_lin),
        linear_to_srgb(b_lin),
    )
}

#[inline]
pub(super) fn display_p3_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let r_lin = srgb_to_linear(r);
    let g_lin = srgb_to_linear(g);
    let b_lin = srgb_to_linear(b);
    display_p3_linear_to_xyz_d65(r_lin, g_lin, b_lin)
}

#[inline]
pub(super) fn xyz_d65_to_display_p3_linear(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let r_lin = 2.493496911941425 * x - 0.9313836179191239 * y - 0.40271078445071684 * z;
    let g_lin = -0.8294889695615747 * x + 1.7626640603183463 * y + 0.02362468584294362 * z;
    let b_lin = 0.03584583024378447 * x - 0.07617238926804182 * y + 0.9568845240076872 * z;
    (r_lin, g_lin, b_lin)
}

#[inline]
pub(super) fn display_p3_linear_to_xyz_d65(r_lin: f64, g_lin: f64, b_lin: f64) -> (f64, f64, f64) {
    let x = 0.4865709486482162 * r_lin + 0.26566769316909306 * g_lin + 0.1982172852343625 * b_lin;
    let y = 0.2289745640697488 * r_lin + 0.6917393218360765 * g_lin + 0.07928611409417459 * b_lin;
    let z = 0.0000000000000000 * r_lin + 0.04511338185890264 * g_lin + 1.043944368900976 * b_lin;
    (x, y, z)
}

#[inline]
pub(super) fn srgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;

    if d.abs() < 1e-4 {
        return (f64::NAN, 0.0, l * 100.0);
    }

    let denom = l.min(1.0 - l);
    let mut s = if denom.abs() < 1e-5 {
        0.0
    } else {
        (max - l) / denom
    };

    let mut h = if max == r {
        (g - b) / d + (if g < b { 6.0 } else { 0.0 })
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } * 60.0;

    if s < 0.0 {
        s = -s;
        h += 180.0;
    }

    h = (h % 360.0 + 360.0) % 360.0;

    (h, s * 100.0, l * 100.0)
}

#[inline]
pub(super) fn hsl_to_srgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let mut h_norm = if h.is_nan() { 0.0 } else { h % 360.0 };
    if h_norm < 0.0 {
        h_norm += 360.0;
    }
    let s_ratio = s / 100.0;
    let l_ratio = l / 100.0;

    let f = |n: f64| {
        let k = (n + h_norm / 30.0) % 12.0;
        let a = s_ratio * l_ratio.min(1.0 - l_ratio);
        l_ratio - a * (-1.0f64).max((k - 3.0).min(9.0 - k).min(1.0))
    };

    (f(0.0), f(8.0), f(4.0))
}

#[inline]
pub(super) fn srgb_to_hwb(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d.abs() < 1e-4 {
        f64::NAN
    } else {
        let mut h = if max == r {
            (g - b) / d + (if g < b { 6.0 } else { 0.0 })
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        } * 60.0;
        if h >= 360.0 {
            h -= 360.0;
        } else if h < 0.0 {
            h += 360.0;
        }
        h
    };
    let w = min * 100.0;
    let bk = (1.0 - max) * 100.0;
    (h, w, bk)
}

#[inline]
pub(super) fn hwb_to_srgb(h: f64, w: f64, bk: f64) -> (f64, f64, f64) {
    let w_ratio = w / 100.0;
    let b_ratio = bk / 100.0;
    if w_ratio + b_ratio >= 1.0 && w_ratio >= 0.0 && b_ratio >= 0.0 {
        let gray = w_ratio / (w_ratio + b_ratio);
        return (gray, gray, gray);
    }
    let (r, g, b) = hsl_to_srgb(h, 100.0, 50.0);
    let factor = 1.0 - w_ratio - b_ratio;
    (
        r * factor + w_ratio,
        g * factor + w_ratio,
        b * factor + w_ratio,
    )
}

#[inline]
pub(super) fn a98_to_linear(c: f64) -> f64 {
    if c >= 0.0 {
        c.powf(563.0 / 256.0)
    } else {
        -(-c).powf(563.0 / 256.0)
    }
}

#[inline]
pub(super) fn linear_to_a98(c: f64) -> f64 {
    if c >= 0.0 {
        c.powf(256.0 / 563.0)
    } else {
        -(-c).powf(256.0 / 563.0)
    }
}

#[inline]
pub(super) fn a98_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let lr = a98_to_linear(r);
    let lg = a98_to_linear(g);
    let lb = a98_to_linear(b);
    let x = 0.5766690429101305 * lr + 0.1855582379065463 * lg + 0.1882286462349947 * lb;
    let y = 0.2973449752546343 * lr + 0.6273635662554661 * lg + 0.07528842322307133 * lb;
    let z = 0.02703136138641234 * lr + 0.07068885253582723 * lg + 0.9913375368376388 * lb;
    (x, y, z)
}

#[inline]
pub(super) fn xyz_d65_to_a98(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let lr = 2.0415879038107465 * x - 0.5650069742724416 * y - 0.34473135077832963 * z;
    let lg = -0.9692436362808795 * x + 1.8759675015077206 * y + 0.04155505740717561 * z;
    let lb = 0.013444280631933074 * x - 0.11836239223101838 * y + 1.0151749943912054 * z;
    (linear_to_a98(lr), linear_to_a98(lg), linear_to_a98(lb))
}

#[inline]
pub(super) fn rec2020_to_linear(c: f64) -> f64 {
    let abs_c = c.abs();
    c.signum() * abs_c.powf(2.4)
}

#[inline]
pub(super) fn linear_to_rec2020(c: f64) -> f64 {
    let abs_c = c.abs();
    c.signum() * abs_c.powf(1.0 / 2.4)
}

#[inline]
pub(super) fn rec2020_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let lr = rec2020_to_linear(r);
    let lg = rec2020_to_linear(g);
    let lb = rec2020_to_linear(b);
    let x = 0.6369580483012914 * lr + 0.14461690358620832 * lg + 0.1688809751641721 * lb;
    let y = 0.2627002120112671 * lr + 0.6779980715188708 * lg + 0.05930171646986196 * lb;
    let z = 0.028072693049087428 * lg + 1.060827237701301 * lb;
    (x, y, z)
}

#[inline]
pub(super) fn xyz_d65_to_rec2020(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let lr = 1.7166511879712674 * x - 0.35567078377639233 * y - 0.25336628137365974 * z;
    let lg = -0.6666843518324892 * x + 1.6164812366370832 * y + 0.01576854581391113 * z;
    let lb = 0.017639857445310783 * x - 0.042770613257808524 * y + 0.9422432824707304 * z;
    (
        linear_to_rec2020(lr),
        linear_to_rec2020(lg),
        linear_to_rec2020(lb),
    )
}

#[inline]
pub(super) fn prophoto_to_linear(c: f64) -> f64 {
    let abs_c = c.abs();
    let et = 1.0 / 512.0;
    if abs_c <= 16.0 * et {
        c / 16.0
    } else {
        c.signum() * abs_c.powf(1.8)
    }
}

#[inline]
pub(super) fn linear_to_prophoto(c: f64) -> f64 {
    let abs_c = c.abs();
    let et = 1.0 / 512.0;
    if abs_c <= et {
        16.0 * c
    } else {
        c.signum() * abs_c.powf(1.0 / 1.8)
    }
}

#[inline]
pub(super) fn prophoto_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let lr = prophoto_to_linear(r);
    let lg = prophoto_to_linear(g);
    let lb = prophoto_to_linear(b);
    let x50 = 0.7977604896723027 * lr + 0.1351917082360734 * lg + 0.03135345974868837 * lb;
    let y50 = 0.2880402092211585 * lr + 0.7118741325166872 * lg + 0.00008565826215434195 * lb;
    let z50 = 0.82521 * lb;
    xyz_d50_to_xyz_d65(x50, y50, z50)
}

#[inline]
pub(super) fn xyz_d65_to_prophoto(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let (x50, y50, z50) = xyz_d65_to_xyz_d50(x, y, z);
    let lr = 1.3457989731028281 * x50 - 0.25558010007997534 * y50 - 0.05111183046351378 * z50;
    let lg = -0.5446224939028347 * x50 + 1.5082327413137052 * y50 + 0.020536032391402226 * z50;
    let lb = 1.2119675456389454 * z50;
    (
        linear_to_prophoto(lr),
        linear_to_prophoto(lg),
        linear_to_prophoto(lb),
    )
}

#[inline]
pub(super) fn lab_to_lch(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let mut c = a.hypot(b);
    let h = if c < 0.02 {
        c = 0.0;
        f64::NAN
    } else {
        (b.atan2(a).to_degrees() % 360.0 + 360.0) % 360.0
    };
    (l, c, h)
}

#[inline]
pub(super) fn lch_to_lab(l: f64, c: f64, h: f64) -> (f64, f64, f64) {
    let rad = if h.is_nan() { 0.0 } else { h.to_radians() };
    let a = c * rad.cos();
    let b = c * rad.sin();
    (l, a, b)
}

#[inline]
pub(super) fn oklab_to_oklch(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let mut c = a.hypot(b);
    let h = if c < 0.0001 {
        c = 0.0;
        f64::NAN
    } else {
        (b.atan2(a).to_degrees() % 360.0 + 360.0) % 360.0
    };
    (l, c, h)
}

#[inline]
pub(super) fn oklch_to_oklab(l: f64, c: f64, h: f64) -> (f64, f64, f64) {
    let rad = if h.is_nan() { 0.0 } else { h.to_radians() };
    let a = c * rad.cos();
    let b = c * rad.sin();
    (l, a, b)
}

mod mix;
mod spaces;

pub use mix::{format_color_val, interpolate_angle, interpolate_color_mix, parse_color_val};
pub use spaces::convert_color;
