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
    pub c1: f32, // NaN represents none
    pub c2: f32, // NaN represents none
    pub c3: f32, // NaN represents none
    pub alpha: f32, // NaN represents none
}

impl ColorVal {
    pub fn new(space: ColorSpace, c1: f32, c2: f32, c3: f32, alpha: f32) -> Self {
        let alpha = if alpha.is_nan() { alpha } else { alpha.clamp(0.0, 1.0) };
        Self { space, c1, c2, c3, alpha }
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
fn srgb_to_linear(c: f64) -> f64 {
    let abs_c = c.abs();
    if abs_c <= 0.04045 {
        c / 12.92
    } else {
        c.signum() * ((abs_c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f64) -> f64 {
    let abs_c = c.abs();
    if abs_c <= 0.0031308 {
        12.92 * c
    } else {
        c.signum() * (1.055 * abs_c.powf(1.0 / 2.4) - 0.055)
    }
}

#[inline]
fn linear_srgb_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let x = (506752.0 / 1228815.0) * r + (87881.0 / 245763.0) * g + (12673.0 / 70218.0) * b;
    let y = (87098.0 / 409605.0) * r + (175762.0 / 245763.0) * g + (12673.0 / 175545.0) * b;
    let z = (7918.0 / 409605.0) * r + (87881.0 / 737289.0) * g + (1001167.0 / 1053270.0) * b;
    (x, y, z)
}

#[inline]
fn xyz_d65_to_linear_srgb(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let r = 3.2409699419045226 * x - 1.537383177570094 * y - 0.4986107602930034 * z;
    let g = -0.9692436362808796 * x + 1.8759675015077202 * y + 0.04155505740717559 * z;
    let b = 0.05563007969699366 * x - 0.20397695888897652 * y + 1.0569715142428786 * z;
    (r, g, b)
}

#[inline]
fn xyz_d65_to_xyz_d50(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let x50 = 1.0479297925449969 * x + 0.022946870601609652 * y - 0.05019226628920524 * z;
    let y50 = 0.02962780877005599 * x + 0.9904344267538799 * y - 0.017073799063418826 * z;
    let z50 = -0.009243040646204504 * x + 0.015055191490298152 * y + 0.7518742814281371 * z;
    (x50, y50, z50)
}

#[inline]
fn xyz_d50_to_xyz_d65(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let x65 = 0.9554734214880750 * x - 0.0230984549487646 * y + 0.0632592432005707 * z;
    let y65 = -0.0283697093338639 * x + 1.0099953980813041 * y + 0.0210414411919173 * z;
    let z65 = 0.0123140148644820 * x - 0.0205076492988990 * y + 1.3303659262421239 * z;
    (x65, y65, z65)
}

#[inline]
fn xyz_d50_to_lab(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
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
fn lab_to_xyz_d50(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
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
    let y = YN * (if l > K * E { ((l + 16.0) / 116.0).powi(3) } else { l / K });
    let z = ZN * f_inv(fz);
    (x, y, z)
}

#[inline]
fn xyz_d65_to_oklab(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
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
fn oklab_to_xyz_d65(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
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
fn xyz_d65_to_display_p3(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let (r_lin, g_lin, b_lin) = xyz_d65_to_display_p3_linear(x, y, z);
    (linear_to_srgb(r_lin), linear_to_srgb(g_lin), linear_to_srgb(b_lin))
}

#[inline]
fn display_p3_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let r_lin = srgb_to_linear(r);
    let g_lin = srgb_to_linear(g);
    let b_lin = srgb_to_linear(b);
    display_p3_linear_to_xyz_d65(r_lin, g_lin, b_lin)
}

#[inline]
fn xyz_d65_to_display_p3_linear(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let r_lin = 2.493496911941425 * x - 0.9313836179191239 * y - 0.40271078445071684 * z;
    let g_lin = -0.8294889695615747 * x + 1.7626640603183463 * y + 0.02362468584294362 * z;
    let b_lin = 0.03584583024378447 * x - 0.07617238926804182 * y + 0.9568845240076872 * z;
    (r_lin, g_lin, b_lin)
}

#[inline]
fn display_p3_linear_to_xyz_d65(r_lin: f64, g_lin: f64, b_lin: f64) -> (f64, f64, f64) {
    let x = 0.4865709486482162 * r_lin + 0.26566769316909306 * g_lin + 0.1982172852343625 * b_lin;
    let y = 0.2289745640697488 * r_lin + 0.6917393218360765 * g_lin + 0.07928611409417459 * b_lin;
    let z = 0.0000000000000000 * r_lin + 0.04511338185890264 * g_lin + 1.043944368900976 * b_lin;
    (x, y, z)
}

#[inline]
fn srgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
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
fn hsl_to_srgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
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
fn srgb_to_hwb(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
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
fn hwb_to_srgb(h: f64, w: f64, bk: f64) -> (f64, f64, f64) {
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
fn a98_to_linear(c: f64) -> f64 {
    if c >= 0.0 {
        c.powf(563.0 / 256.0)
    } else {
        -(-c).powf(563.0 / 256.0)
    }
}

#[inline]
fn linear_to_a98(c: f64) -> f64 {
    if c >= 0.0 {
        c.powf(256.0 / 563.0)
    } else {
        -(-c).powf(256.0 / 563.0)
    }
}

#[inline]
fn a98_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let lr = a98_to_linear(r);
    let lg = a98_to_linear(g);
    let lb = a98_to_linear(b);
    let x = 0.5766690429101305 * lr + 0.1855582379065463 * lg + 0.1882286462349947 * lb;
    let y = 0.2973449752546343 * lr + 0.6273635662554661 * lg + 0.07528842322307133 * lb;
    let z = 0.02703136138641234 * lr + 0.07068885253582723 * lg + 0.9913375368376388 * lb;
    (x, y, z)
}

#[inline]
fn xyz_d65_to_a98(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let lr = 2.0415879038107465 * x - 0.5650069742724416 * y - 0.34473135077832963 * z;
    let lg = -0.9692436362808795 * x + 1.8759675015077206 * y + 0.04155505740717561 * z;
    let lb = 0.013444280631933074 * x - 0.11836239223101838 * y + 1.0151749943912054 * z;
    (linear_to_a98(lr), linear_to_a98(lg), linear_to_a98(lb))
}

#[inline]
fn rec2020_to_linear(c: f64) -> f64 {
    let abs_c = c.abs();
    c.signum() * abs_c.powf(2.4)
}

#[inline]
fn linear_to_rec2020(c: f64) -> f64 {
    let abs_c = c.abs();
    c.signum() * abs_c.powf(1.0 / 2.4)
}

#[inline]
fn rec2020_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let lr = rec2020_to_linear(r);
    let lg = rec2020_to_linear(g);
    let lb = rec2020_to_linear(b);
    let x = 0.6369580483012914 * lr + 0.14461690358620832 * lg + 0.1688809751641721 * lb;
    let y = 0.2627002120112671 * lr + 0.6779980715188708 * lg + 0.05930171646986196 * lb;
    let z = 0.028072693049087428 * lg + 1.060827237701301 * lb;
    (x, y, z)
}

#[inline]
fn xyz_d65_to_rec2020(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let lr = 1.7166511879712674 * x - 0.35567078377639233 * y - 0.25336628137365974 * z;
    let lg = -0.6666843518324892 * x + 1.6164812366370832 * y + 0.01576854581391113 * z;
    let lb = 0.017639857445310783 * x - 0.042770613257808524 * y + 0.9422432824707304 * z;
    (linear_to_rec2020(lr), linear_to_rec2020(lg), linear_to_rec2020(lb))
}

#[inline]
fn prophoto_to_linear(c: f64) -> f64 {
    let abs_c = c.abs();
    let et = 1.0 / 512.0;
    if abs_c <= 16.0 * et {
        c / 16.0
    } else {
        c.signum() * abs_c.powf(1.8)
    }
}

#[inline]
fn linear_to_prophoto(c: f64) -> f64 {
    let abs_c = c.abs();
    let et = 1.0 / 512.0;
    if abs_c <= et {
        16.0 * c
    } else {
        c.signum() * abs_c.powf(1.0 / 1.8)
    }
}

#[inline]
fn prophoto_to_xyz_d65(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let lr = prophoto_to_linear(r);
    let lg = prophoto_to_linear(g);
    let lb = prophoto_to_linear(b);
    let x50 = 0.7977604896723027 * lr + 0.1351917082360734 * lg + 0.03135345974868837 * lb;
    let y50 = 0.2880402092211585 * lr + 0.7118741325166872 * lg + 0.00008565826215434195 * lb;
    let z50 = 0.82521 * lb;
    xyz_d50_to_xyz_d65(x50, y50, z50)
}

#[inline]
fn xyz_d65_to_prophoto(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let (x50, y50, z50) = xyz_d65_to_xyz_d50(x, y, z);
    let lr = 1.3457989731028281 * x50 - 0.25558010007997534 * y50 - 0.05111183046351378 * z50;
    let lg = -0.5446224939028347 * x50 + 1.5082327413137052 * y50 + 0.020536032391402226 * z50;
    let lb = 1.2119675456389454 * z50;
    (linear_to_prophoto(lr), linear_to_prophoto(lg), linear_to_prophoto(lb))
}

#[inline]
fn lab_to_lch(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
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
fn lch_to_lab(l: f64, c: f64, h: f64) -> (f64, f64, f64) {
    let rad = if h.is_nan() { 0.0 } else { h.to_radians() };
    let a = c * rad.cos();
    let b = c * rad.sin();
    (l, a, b)
}

#[inline]
fn oklab_to_oklch(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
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
fn oklch_to_oklab(l: f64, c: f64, h: f64) -> (f64, f64, f64) {
    let rad = if h.is_nan() { 0.0 } else { h.to_radians() };
    let a = c * rad.cos();
    let b = c * rad.sin();
    (l, a, b)
}

// ---------------------------------------------------------------------------
// Full Pipeline Color Conversion with `none` Tracking
// ---------------------------------------------------------------------------

/// Converts any [`ColorVal`] to any target [`ColorSpace`], properly handling missing (`none`) components.
pub fn convert_color(color: &ColorVal, target: ColorSpace) -> ColorVal {
    if color.space == target {
        return *color;
    }

    let all_none = color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan();
    if all_none {
        return ColorVal::new(target, f32::NAN, f32::NAN, f32::NAN, color.alpha);
    }

    // Direct Polar <-> Cartesian within same model
    match (color.space, target) {
        (ColorSpace::Lab, ColorSpace::Lch) => {
            let l = color.c1;
            let a_nan = color.c2.is_nan();
            let b_nan = color.c3.is_nan();
            if a_nan && b_nan {
                return ColorVal::new(ColorSpace::Lch, l, f32::NAN, f32::NAN, color.alpha);
            }
            let a_val = if a_nan { 0.0 } else { color.c2 as f64 };
            let b_val = if b_nan { 0.0 } else { color.c3 as f64 };
            let c = a_val.hypot(b_val) as f32;
            let h = if a_nan && b_val == 0.0 {
                f32::NAN
            } else if b_nan && a_val == 0.0 {
                f32::NAN
            } else if c < 0.02 {
                f32::NAN
            } else {
                ((b_val.atan2(a_val).to_degrees() % 360.0 + 360.0) % 360.0) as f32
            };
            return ColorVal::new(ColorSpace::Lch, l, c, h, color.alpha);
        }
        (ColorSpace::Lch, ColorSpace::Lab) => {
            let l = color.c1;
            let c_nan = color.c2.is_nan();
            let h_nan = color.c3.is_nan();
            if c_nan && h_nan {
                return ColorVal::new(ColorSpace::Lab, l, f32::NAN, f32::NAN, color.alpha);
            }
            if c_nan {
                return ColorVal::new(ColorSpace::Lab, l, f32::NAN, f32::NAN, color.alpha);
            }
            let c_val = color.c2 as f64;
            if h_nan {
                return ColorVal::new(ColorSpace::Lab, l, c_val as f32, 0.0, color.alpha);
            }
            let rad = (color.c3 as f64).to_radians();
            let a = (c_val * rad.cos()) as f32;
            let b = (c_val * rad.sin()) as f32;
            return ColorVal::new(ColorSpace::Lab, l, a, b, color.alpha);
        }
        (ColorSpace::Oklab, ColorSpace::Oklch) => {
            let l = color.c1;
            let a_nan = color.c2.is_nan();
            let b_nan = color.c3.is_nan();
            if a_nan && b_nan {
                return ColorVal::new(ColorSpace::Oklch, l, f32::NAN, f32::NAN, color.alpha);
            }
            let a_val = if a_nan { 0.0 } else { color.c2 as f64 };
            let b_val = if b_nan { 0.0 } else { color.c3 as f64 };
            let c = a_val.hypot(b_val) as f32;
            let h = if a_nan && b_val == 0.0 {
                f32::NAN
            } else if b_nan && a_val == 0.0 {
                f32::NAN
            } else if c < 0.0001 {
                f32::NAN
            } else {
                ((b_val.atan2(a_val).to_degrees() % 360.0 + 360.0) % 360.0) as f32
            };
            return ColorVal::new(ColorSpace::Oklch, l, c, h, color.alpha);
        }
        (ColorSpace::Oklch, ColorSpace::Oklab) => {
            let l = color.c1;
            let c_nan = color.c2.is_nan();
            let h_nan = color.c3.is_nan();
            if c_nan && h_nan {
                return ColorVal::new(ColorSpace::Oklab, l, f32::NAN, f32::NAN, color.alpha);
            }
            if c_nan {
                return ColorVal::new(ColorSpace::Oklab, l, f32::NAN, f32::NAN, color.alpha);
            }
            let c_val = color.c2 as f64;
            if h_nan {
                return ColorVal::new(ColorSpace::Oklab, l, c_val as f32, 0.0, color.alpha);
            }
            let rad = (color.c3 as f64).to_radians();
            let a = (c_val * rad.cos()) as f32;
            let b = (c_val * rad.sin()) as f32;
            return ColorVal::new(ColorSpace::Oklab, l, a, b, color.alpha);
        }
        (ColorSpace::Hsl, ColorSpace::Hwb) => {
            let h = if color.c1.is_nan() { f32::NAN } else { color.c1 };
            if color.c2.is_nan() && color.c3.is_nan() {
                return ColorVal::new(ColorSpace::Hwb, f32::NAN, f32::NAN, f32::NAN, color.alpha);
            }
            let s = if color.c2.is_nan() { 0.0 } else { color.c2 as f64 };
            let l = if color.c3.is_nan() { 0.0 } else { color.c3 as f64 };
            let (r, g, b) = hsl_to_srgb(if h.is_nan() { 0.0 } else { h as f64 }, s, l);
            let (_, w, bk) = srgb_to_hwb(r, g, b);
            let is_achromatic = color.c2.is_nan() || s <= 0.01 || (r - g).abs() < 1e-4 && (g - b).abs() < 1e-4;
            let out_h = if is_achromatic || h.is_nan() { f32::NAN } else { h };
            return ColorVal::new(
                ColorSpace::Hwb,
                out_h,
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { w as f32 },
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { bk as f32 },
                color.alpha,
            );
        }
        (ColorSpace::Hwb, ColorSpace::Hsl) => {
            let h = if color.c1.is_nan() { f32::NAN } else { color.c1 };
            if color.c2.is_nan() && color.c3.is_nan() {
                return ColorVal::new(ColorSpace::Hsl, h, f32::NAN, f32::NAN, color.alpha);
            }
            let w = if color.c2.is_nan() { 0.0 } else { color.c2 as f64 };
            let bk = if color.c3.is_nan() { 0.0 } else { color.c3 as f64 };
            let (r, g, b) = hwb_to_srgb(if h.is_nan() { 0.0 } else { h as f64 }, w, bk);
            let (_, s, l) = srgb_to_hsl(r, g, b);
            let is_achromatic = (w + bk) >= 99.99;
            let out_h = if is_achromatic || h.is_nan() { f32::NAN } else { h };
            return ColorVal::new(
                ColorSpace::Hsl,
                out_h,
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { s as f32 },
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { l as f32 },
                color.alpha,
            );
        }
        (ColorSpace::Hsl, ColorSpace::Srgb) => {
            let h = if color.c1.is_nan() { 0.0 } else { color.c1 as f64 };
            let s = if color.c2.is_nan() { 0.0 } else { color.c2 as f64 };
            let l = if color.c3.is_nan() { 0.0 } else { color.c3 as f64 };
            let (r, g, b) = hsl_to_srgb(h, s, l);
            return ColorVal::new(
                ColorSpace::Srgb,
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { r as f32 },
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { g as f32 },
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { b as f32 },
                color.alpha,
            );
        }
        (ColorSpace::Hwb, ColorSpace::Srgb) => {
            let h = if color.c1.is_nan() { 0.0 } else { color.c1 as f64 };
            let w = if color.c2.is_nan() { 0.0 } else { color.c2 as f64 };
            let bk = if color.c3.is_nan() { 0.0 } else { color.c3 as f64 };
            let (r, g, b) = hwb_to_srgb(h, w, bk);
            return ColorVal::new(
                ColorSpace::Srgb,
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { r as f32 },
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { g as f32 },
                if color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { b as f32 },
                color.alpha,
            );
        }

        (ColorSpace::Srgb, ColorSpace::Hsl) => {
            let (h, s, l) = srgb_to_hsl(
                if color.c1.is_nan() { 0.0 } else { color.c1 as f64 },
                if color.c2.is_nan() { 0.0 } else { color.c2 as f64 },
                if color.c3.is_nan() { 0.0 } else { color.c3 as f64 },
            );
            return ColorVal::new(
                ColorSpace::Hsl,
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { h as f32 },
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { s as f32 },
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { l as f32 },
                color.alpha,
            );
        }
        (ColorSpace::Srgb, ColorSpace::Hwb) => {
            let (h, w, bk) = srgb_to_hwb(
                if color.c1.is_nan() { 0.0 } else { color.c1 as f64 },
                if color.c2.is_nan() { 0.0 } else { color.c2 as f64 },
                if color.c3.is_nan() { 0.0 } else { color.c3 as f64 },
            );
            return ColorVal::new(
                ColorSpace::Hwb,
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { h as f32 },
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { w as f32 },
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() { f32::NAN } else { bk as f32 },
                color.alpha,
            );
        }

        _ => {}
    }

    // Step A: Convert input to XYZ D65
    let c1 = if color.c1.is_nan() { 0.0 } else { color.c1 as f64 };
    let c2 = if color.c2.is_nan() { 0.0 } else { color.c2 as f64 };
    let c3 = if color.c3.is_nan() { 0.0 } else { color.c3 as f64 };

    let (x65, y65, z65) = match color.space {
        ColorSpace::Srgb => {
            let r_lin = srgb_to_linear(c1);
            let g_lin = srgb_to_linear(c2);
            let b_lin = srgb_to_linear(c3);
            linear_srgb_to_xyz_d65(r_lin, g_lin, b_lin)
        }
        ColorSpace::SrgbLinear => linear_srgb_to_xyz_d65(c1, c2, c3),
        ColorSpace::DisplayP3 => display_p3_to_xyz_d65(c1, c2, c3),
        ColorSpace::DisplayP3Linear => display_p3_linear_to_xyz_d65(c1, c2, c3),
        ColorSpace::XyzD65 => (c1, c2, c3),
        ColorSpace::XyzD50 => xyz_d50_to_xyz_d65(c1, c2, c3),
        ColorSpace::Lab => {
            let (x50, y50, z50) = lab_to_xyz_d50(c1, c2, c3);
            xyz_d50_to_xyz_d65(x50, y50, z50)
        }
        ColorSpace::Lch => {
            let (l, a, b) = lch_to_lab(c1, c2, c3);
            let (x50, y50, z50) = lab_to_xyz_d50(l, a, b);
            xyz_d50_to_xyz_d65(x50, y50, z50)
        }
        ColorSpace::Oklab => oklab_to_xyz_d65(c1, c2, c3),
        ColorSpace::Oklch => {
            let (l, a, b) = oklch_to_oklab(c1, c2, c3);
            oklab_to_xyz_d65(l, a, b)
        }
        ColorSpace::Hsl => {
            let (r, g, b) = hsl_to_srgb(c1, c2, c3);
            let r_lin = srgb_to_linear(r);
            let g_lin = srgb_to_linear(g);
            let b_lin = srgb_to_linear(b);
            linear_srgb_to_xyz_d65(r_lin, g_lin, b_lin)
        }
        ColorSpace::Hwb => {
            let (r, g, b) = hwb_to_srgb(c1, c2, c3);
            let r_lin = srgb_to_linear(r);
            let g_lin = srgb_to_linear(g);
            let b_lin = srgb_to_linear(b);
            linear_srgb_to_xyz_d65(r_lin, g_lin, b_lin)
        }
        ColorSpace::A98Rgb => a98_to_xyz_d65(c1, c2, c3),
        ColorSpace::Rec2020 => rec2020_to_xyz_d65(c1, c2, c3),
        ColorSpace::ProphotoRgb => prophoto_to_xyz_d65(c1, c2, c3),
    };

    let is_achromatic = match color.space {
        ColorSpace::Srgb | ColorSpace::SrgbLinear | ColorSpace::DisplayP3 | ColorSpace::DisplayP3Linear => {
            (c1 - c2).abs() < 1e-4 && (c2 - c3).abs() < 1e-4
        }
        ColorSpace::Hsl => color.c2.is_nan() || color.c2 <= 0.01 || (color.c3 - 100.0).abs() < 0.01 || color.c3 <= 0.01,
        ColorSpace::Hwb => color.c2 + color.c3 >= 99.99,
        ColorSpace::Lab | ColorSpace::Oklab => color.c2.hypot(color.c3) < 1e-4,
        ColorSpace::Lch | ColorSpace::Oklch => color.c2 < 1e-4,
        _ => (x65 - y65).abs() < 1e-4 && (y65 - z65).abs() < 1e-4,
    };

    // Step B: Convert XYZ D65 to target space
    let (mut out1, mut out2, mut out3) = match target {
        ColorSpace::Srgb => {
            let (r_lin, g_lin, b_lin) = xyz_d65_to_linear_srgb(x65, y65, z65);
            (linear_to_srgb(r_lin), linear_to_srgb(g_lin), linear_to_srgb(b_lin))
        }
        ColorSpace::SrgbLinear => xyz_d65_to_linear_srgb(x65, y65, z65),
        ColorSpace::DisplayP3 => xyz_d65_to_display_p3(x65, y65, z65),
        ColorSpace::DisplayP3Linear => xyz_d65_to_display_p3_linear(x65, y65, z65),
        ColorSpace::A98Rgb => xyz_d65_to_a98(x65, y65, z65),
        ColorSpace::Rec2020 => xyz_d65_to_rec2020(x65, y65, z65),
        ColorSpace::ProphotoRgb => xyz_d65_to_prophoto(x65, y65, z65),
        ColorSpace::XyzD65 => (x65, y65, z65),
        ColorSpace::XyzD50 => xyz_d65_to_xyz_d50(x65, y65, z65),
        ColorSpace::Lab => {
            let (x50, y50, z50) = xyz_d65_to_xyz_d50(x65, y65, z65);
            let (l, a, b) = xyz_d50_to_lab(x50, y50, z50);
            if is_achromatic {
                (l, 0.0, 0.0)
            } else {
                (l, a, b)
            }
        }
        ColorSpace::Lch => {
            let (x50, y50, z50) = xyz_d65_to_xyz_d50(x65, y65, z65);
            let (l, a, b) = xyz_d50_to_lab(x50, y50, z50);
            if is_achromatic {
                (l, 0.0, f64::NAN)
            } else {
                lab_to_lch(l, a, b)
            }
        }
        ColorSpace::Oklab => {
            let (l, a, b) = xyz_d65_to_oklab(x65, y65, z65);
            if is_achromatic {
                (l, 0.0, 0.0)
            } else {
                (l, a, b)
            }
        }
        ColorSpace::Oklch => {
            let (l, a, b) = xyz_d65_to_oklab(x65, y65, z65);
            if is_achromatic {
                (l, 0.0, f64::NAN)
            } else {
                oklab_to_oklch(l, a, b)
            }
        }
        ColorSpace::Hsl => {
            let (r_lin, g_lin, b_lin) = xyz_d65_to_linear_srgb(x65, y65, z65);
            let (r, g, b) = (linear_to_srgb(r_lin), linear_to_srgb(g_lin), linear_to_srgb(b_lin));
            let (h, s, l) = srgb_to_hsl(r, g, b);
            if is_achromatic {
                (f64::NAN, 0.0, l)
            } else {
                (h, s, l)
            }
        }
        ColorSpace::Hwb => {
            let (r_lin, g_lin, b_lin) = xyz_d65_to_linear_srgb(x65, y65, z65);
            let (r, g, b) = (linear_to_srgb(r_lin), linear_to_srgb(g_lin), linear_to_srgb(b_lin));
            let (h, w, bk) = srgb_to_hwb(r, g, b);
            if is_achromatic {
                (f64::NAN, w, bk)
            } else {
                (h, w, bk)
            }
        }
    };

    // Step C: Restore missing `none` components per CSS Color 4 § 12.2
    let is_src_lightness_nan = match color.space {
        ColorSpace::Lab | ColorSpace::Lch | ColorSpace::Oklab | ColorSpace::Oklch => color.c1.is_nan(),
        ColorSpace::Hsl => color.c3.is_nan(),
        ColorSpace::Hwb => color.c2.is_nan() && color.c3.is_nan(),
        _ => false,
    };
    if is_src_lightness_nan {
        match target {
            ColorSpace::Lab | ColorSpace::Lch | ColorSpace::Oklab | ColorSpace::Oklch => out1 = f64::NAN,
            ColorSpace::Hsl => out3 = f64::NAN,
            _ => {}
        }
    }

    let is_src_chroma_nan = match color.space {
        ColorSpace::Lch | ColorSpace::Oklch => color.c2.is_nan(),
        ColorSpace::Hsl => color.c2.is_nan(),
        ColorSpace::Lab | ColorSpace::Oklab => color.c2.is_nan() && color.c3.is_nan(),
        _ => false,
    };
    if is_src_chroma_nan {
        match target {
            ColorSpace::Lch | ColorSpace::Oklch => out2 = f64::NAN,
            ColorSpace::Hsl => out2 = f64::NAN,
            ColorSpace::Lab | ColorSpace::Oklab => {
                out2 = f64::NAN;
                out3 = f64::NAN;
            }
            _ => {}
        }
    }

    if is_src_chroma_nan && target.is_polar() {
        if matches!(target, ColorSpace::Hsl | ColorSpace::Hwb) {
            out1 = f64::NAN;
        } else {
            out3 = f64::NAN;
        }
    }

    if color.space == ColorSpace::Hwb && color.c2.is_nan() && color.c3.is_nan() {
        match target {
            ColorSpace::Lch | ColorSpace::Oklch => {
                out1 = f64::NAN;
                out2 = f64::NAN;
            }
            ColorSpace::Lab | ColorSpace::Oklab => {
                out1 = f64::NAN;
                out2 = f64::NAN;
                out3 = f64::NAN;
            }
            ColorSpace::Hsl => {
                out2 = f64::NAN;
                out3 = f64::NAN;
            }
            _ => {}
        }
    }

    if is_src_lightness_nan && is_src_chroma_nan && target == ColorSpace::Hwb {
        out2 = f64::NAN;
        out3 = f64::NAN;
    }

    // Preserve hue if source had missing hue
    let is_src_hue_nan = match color.space {
        ColorSpace::Lch | ColorSpace::Oklch => color.c3.is_nan(),
        ColorSpace::Hsl | ColorSpace::Hwb => color.c1.is_nan(),
        _ => false,
    };
    if is_src_hue_nan && target.is_polar() {
        if matches!(target, ColorSpace::Hsl | ColorSpace::Hwb) {
            out1 = f64::NAN;
        } else {
            out3 = f64::NAN;
        }
    }

    // Preserve a/b between Lab and Oklab
    if color.space == ColorSpace::Oklab && target == ColorSpace::Lab {
        if color.c1.is_nan() { out1 = f64::NAN; }
        if color.c2.is_nan() { out2 = f64::NAN; }
        if color.c3.is_nan() { out3 = f64::NAN; }
    } else if color.space == ColorSpace::Lab && target == ColorSpace::Oklab {
        if color.c1.is_nan() { out1 = f64::NAN; }
        if color.c2.is_nan() { out2 = f64::NAN; }
        if color.c3.is_nan() { out3 = f64::NAN; }
    }

    // Preserve missing channels between 3-component spaces (srgb, display-p3, xyz, etc.)
    if matches!(color.space, ColorSpace::Srgb | ColorSpace::SrgbLinear | ColorSpace::DisplayP3 | ColorSpace::DisplayP3Linear | ColorSpace::XyzD65 | ColorSpace::XyzD50)
        && matches!(target, ColorSpace::Srgb | ColorSpace::SrgbLinear | ColorSpace::DisplayP3 | ColorSpace::DisplayP3Linear | ColorSpace::XyzD65 | ColorSpace::XyzD50)
    {
        if color.c1.is_nan() { out1 = f64::NAN; }
        if color.c2.is_nan() { out2 = f64::NAN; }
        if color.c3.is_nan() { out3 = f64::NAN; }
    }

    ColorVal::new(target, out1 as f32, out2 as f32, out3 as f32, color.alpha)
}

// ---------------------------------------------------------------------------
// Color Value Formatting & Interpolation
// ---------------------------------------------------------------------------

use super::parse::{format_alpha_float, format_num, format_percent};

/// Formats a [`ColorVal`] into its exact CSS Color 4 & 5 computed value string.
pub fn format_color_val(color: &ColorVal) -> String {
    let alpha_str = if color.alpha.is_nan() {
        " / none".to_string()
    } else if (color.alpha - 1.0).abs() < 1e-4 {
        "".to_string()
    } else {
        format!(" / {}", format_num(color.alpha))
    };

    match color.space {
        ColorSpace::Lab => {
            let l_str = if color.c1.is_nan() { "none".to_string() } else { format_num(color.c1.clamp(0.0, 100.0)) };
            let a_str = if color.c2.is_nan() { "none".to_string() } else { format_num(color.c2) };
            let b_str = if color.c3.is_nan() { "none".to_string() } else { format_num(color.c3) };
            format!("lab({l_str} {a_str} {b_str}{alpha_str})")
        }
        ColorSpace::Lch => {
            let l_str = if color.c1.is_nan() { "none".to_string() } else { format_num(color.c1.clamp(0.0, 100.0)) };
            let c_str = if color.c2.is_nan() { "none".to_string() } else { format_num(color.c2.max(0.0)) };
            let h_str = if color.c3.is_nan() { "none".to_string() } else { format_num((color.c3 % 360.0 + 360.0) % 360.0) };
            format!("lch({l_str} {c_str} {h_str}{alpha_str})")
        }
        ColorSpace::Oklab => {
            let l_str = if color.c1.is_nan() { "none".to_string() } else { format_num(color.c1.clamp(0.0, 1.0)) };
            let a_str = if color.c2.is_nan() { "none".to_string() } else { format_num(color.c2) };
            let b_str = if color.c3.is_nan() { "none".to_string() } else { format_num(color.c3) };
            format!("oklab({l_str} {a_str} {b_str}{alpha_str})")
        }
        ColorSpace::Oklch => {
            let l_str = if color.c1.is_nan() { "none".to_string() } else { format_num(color.c1.clamp(0.0, 1.0)) };
            let c_str = if color.c2.is_nan() { "none".to_string() } else { format_num(color.c2.max(0.0)) };
            let h_str = if color.c3.is_nan() { "none".to_string() } else { format_num((color.c3 % 360.0 + 360.0) % 360.0) };
            format!("oklch({l_str} {c_str} {h_str}{alpha_str})")
        }
        ColorSpace::Hsl => {
            if color.has_none() {
                let h_str = if color.c1.is_nan() { "none".to_string() } else { format_num((color.c1 % 360.0 + 360.0) % 360.0) };
                let s_str = if color.c2.is_nan() { "none".to_string() } else { format_percent(color.c2) };
                let l_str = if color.c3.is_nan() { "none".to_string() } else { format_percent(color.c3) };
                format!("hsl({h_str} {s_str} {l_str}{alpha_str})")
            } else {
                let (r, g, b) = hsl_to_srgb(color.c1 as f64, color.c2 as f64, color.c3 as f64);
                let r_u8 = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
                let g_u8 = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
                let b_u8 = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
                if (color.alpha - 1.0).abs() < 1e-4 {
                    format!("rgb({r_u8}, {g_u8}, {b_u8})")
                } else {
                    format!("rgba({r_u8}, {g_u8}, {b_u8}, {})", format_alpha_float(color.alpha))
                }
            }
        }
        ColorSpace::Hwb => {
            if color.has_none() {
                let h_str = if color.c1.is_nan() { "none".to_string() } else { format_num((color.c1 % 360.0 + 360.0) % 360.0) };
                let w_str = if color.c2.is_nan() { "none".to_string() } else { format_percent(color.c2) };
                let b_str = if color.c3.is_nan() { "none".to_string() } else { format_percent(color.c3) };
                format!("hwb({h_str} {w_str} {b_str}{alpha_str})")
            } else {
                let (r, g, b) = hwb_to_srgb(color.c1 as f64, color.c2 as f64, color.c3 as f64);
                let r_u8 = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
                let g_u8 = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
                let b_u8 = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
                if (color.alpha - 1.0).abs() < 1e-4 {
                    format!("rgb({r_u8}, {g_u8}, {b_u8})")
                } else {
                    format!("rgba({r_u8}, {g_u8}, {b_u8}, {})", format_alpha_float(color.alpha))
                }
            }
        }
        ColorSpace::Srgb => {
            let r_str = if color.c1.is_nan() { "none".to_string() } else { format_num(color.c1) };
            let g_str = if color.c2.is_nan() { "none".to_string() } else { format_num(color.c2) };
            let b_str = if color.c3.is_nan() { "none".to_string() } else { format_num(color.c3) };
            format!("color(srgb {r_str} {g_str} {b_str}{alpha_str})")
        }
        _ => {
            let space_name = color.space.name();
            let c1_str = if color.c1.is_nan() { "none".to_string() } else { format_num(color.c1) };
            let c2_str = if color.c2.is_nan() { "none".to_string() } else { format_num(color.c2) };
            let c3_str = if color.c3.is_nan() { "none".to_string() } else { format_num(color.c3) };
            format!("color({space_name} {c1_str} {c2_str} {c3_str}{alpha_str})")
        }
    }
}

pub fn interpolate_angle(h1: f32, h2: f32, w2: f32, method: &str) -> f32 {
    if h1.is_nan() || h2.is_nan() {
        return f32::NAN;
    }
    let mut diff = h2 - h1;
    if method.contains("longer") {
        if diff.abs() < 1e-4 {
            diff = 360.0;
        } else if diff > 0.0 && diff < 180.0 {
            diff -= 360.0;
        } else if diff < 0.0 && diff > -180.0 {
            diff += 360.0;
        }
    } else if method.contains("increasing") {
        if diff < 0.0 {
            diff += 360.0;
        }
    } else if method.contains("decreasing") {
        if diff > 0.0 {
            diff -= 360.0;
        }
    } else {
        // shorter arc (default)
        if diff > 180.0 {
            diff -= 360.0;
        } else if diff < -180.0 {
            diff += 360.0;
        }
    }
    let res = (h1 + diff * w2) % 360.0;
    if res < 0.0 { res + 360.0 } else { res }
}

/// Interpolates two colors in `space` according to CSS Color 4 & 5 § 12.
pub fn interpolate_color_mix(
    space: ColorSpace,
    hue_method: &str,
    c1: &ColorVal,
    w1: f32,
    c2: &ColorVal,
    w2: f32,
    alpha_mult: f32,
) -> ColorVal {
    let mut v1 = convert_color(c1, space);
    let mut v2 = convert_color(c2, space);

    // Missing channel carry-over per CSS Color 4 § 12.2
    if v1.c1.is_nan() && !v2.c1.is_nan() { v1.c1 = v2.c1; }
    else if v2.c1.is_nan() && !v1.c1.is_nan() { v2.c1 = v1.c1; }

    if v1.c2.is_nan() && !v2.c2.is_nan() { v1.c2 = v2.c2; }
    else if v2.c2.is_nan() && !v1.c2.is_nan() { v2.c2 = v1.c2; }

    if v1.c3.is_nan() && !v2.c3.is_nan() { v1.c3 = v2.c3; }
    else if v2.c3.is_nan() && !v1.c3.is_nan() { v2.c3 = v1.c3; }

    if v1.alpha.is_nan() && !v2.alpha.is_nan() { v1.alpha = v2.alpha; }
    else if v2.alpha.is_nan() && !v1.alpha.is_nan() { v2.alpha = v1.alpha; }

    // Alpha interpolation
    let a1 = if v1.alpha.is_nan() { 1.0 } else { v1.alpha };
    let a2 = if v2.alpha.is_nan() { 1.0 } else { v2.alpha };
    let alpha_mix = a1 * w1 + a2 * w2;
    let out_alpha = if v1.alpha.is_nan() && v2.alpha.is_nan() {
        f32::NAN
    } else {
        alpha_mix * alpha_mult
    };

    if alpha_mix <= 1e-6 {
        let (c1, c2, c3) = match space {
            ColorSpace::Hsl | ColorSpace::Hwb => (
                interpolate_angle(v1.c1, v2.c1, w2, hue_method),
                0.0,
                0.0,
            ),
            ColorSpace::Lch | ColorSpace::Oklch => (
                0.0,
                0.0,
                interpolate_angle(v1.c3, v2.c3, w2, hue_method),
            ),
            _ => (0.0, 0.0, 0.0),
        };
        return ColorVal::new(space, c1, c2, c3, out_alpha);
    }

    let (eff_w1, eff_w2) = ((a1 * w1) / alpha_mix, (a2 * w2) / alpha_mix);

    let (out_c1, out_c2, out_c3) = match space {
        ColorSpace::Hsl | ColorSpace::Hwb => {
            // c1 is hue (angle channel: NOT alpha-weighted, uses w2 directly)
            let out_h = interpolate_angle(v1.c1, v2.c1, w2, hue_method);
            let out_2 = if v1.c2.is_nan() && v2.c2.is_nan() { f32::NAN } else { v1.c2 * eff_w1 + v2.c2 * eff_w2 };
            let out_3 = if v1.c3.is_nan() && v2.c3.is_nan() { f32::NAN } else { v1.c3 * eff_w1 + v2.c3 * eff_w2 };
            (out_h, out_2, out_3)
        }
        ColorSpace::Lch | ColorSpace::Oklch => {
            // c3 is hue (angle channel: NOT alpha-weighted, uses w2 directly)
            let out_1 = if v1.c1.is_nan() && v2.c1.is_nan() { f32::NAN } else { v1.c1 * eff_w1 + v2.c1 * eff_w2 };
            let out_2 = if v1.c2.is_nan() && v2.c2.is_nan() { f32::NAN } else { v1.c2 * eff_w1 + v2.c2 * eff_w2 };
            let out_h = interpolate_angle(v1.c3, v2.c3, w2, hue_method);
            (out_1, out_2, out_h)
        }
        _ => {
            let out_1 = if v1.c1.is_nan() && v2.c1.is_nan() { f32::NAN } else { v1.c1 * eff_w1 + v2.c1 * eff_w2 };
            let out_2 = if v1.c2.is_nan() && v2.c2.is_nan() { f32::NAN } else { v1.c2 * eff_w1 + v2.c2 * eff_w2 };
            let out_3 = if v1.c3.is_nan() && v2.c3.is_nan() { f32::NAN } else { v1.c3 * eff_w1 + v2.c3 * eff_w2 };
            (out_1, out_2, out_3)
        }
    };

    ColorVal::new(space, out_c1, out_c2, out_c3, out_alpha)
}

// ---------------------------------------------------------------------------
// Color Value Parsing
// ---------------------------------------------------------------------------

fn split_slash_depth0(s: &str) -> (&str, Option<&str>) {
    let mut depth = 0;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            '/' if depth == 0 => {
                return (s[..i].trim(), Some(s[i + 1..].trim()));
            }
            _ => {}
        }
    }
    (s.trim(), None)
}

fn split_whitespace_depth0(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0;
    let mut start = None;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            c if c.is_whitespace() && depth == 0 => {
                if let Some(st) = start {
                    parts.push(&s[st..i]);
                    start = None;
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(st) = start {
        parts.push(&s[st..]);
    }
    parts
}

fn parse_angle_or_none(s: &str) -> Option<f32> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(f32::NAN);
    }
    if t.starts_with("calc(") || t.starts_with("calc ") || t.starts_with('(') {
        let mut p = super::parse::MathParser::new(t, &[], 360.0);
        return p.parse_expr().map(|v| v.val);
    }
    if let Some(deg) = t.strip_suffix("deg") {
        deg.trim().parse::<f32>().ok()
    } else if let Some(rad) = t.strip_suffix("rad") {
        rad.trim().parse::<f32>().map(|r| r.to_degrees()).ok()
    } else if let Some(grad) = t.strip_suffix("grad") {
        grad.trim().parse::<f32>().map(|g| g * 0.9).ok()
    } else if let Some(turn) = t.strip_suffix("turn") {
        turn.trim().parse::<f32>().map(|t| t * 360.0).ok()
    } else {
        t.parse::<f32>().ok()
    }
}

fn parse_num_or_pct_or_none(s: &str, is_pct_channel: bool) -> Option<f32> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(f32::NAN);
    }
    if t.starts_with("calc(") || t.starts_with("calc ") || t.starts_with('(') {
        let scale = if is_pct_channel { 100.0 } else { 1.0 };
        let mut p = super::parse::MathParser::new(t, &[], scale);
        return p.parse_expr().map(|v| v.val);
    }
    if let Some(pct) = t.strip_suffix('%') {
        let n = pct.trim().parse::<f32>().ok()?;
        if is_pct_channel {
            Some(n)
        } else {
            Some(n / 100.0)
        }
    } else {
        t.parse::<f32>().ok()
    }
}

fn parse_scaled_channel(s: &str, pct_scale: f32) -> Option<f32> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(f32::NAN);
    }
    if t.starts_with("calc(") || t.starts_with("calc ") || t.starts_with('(') {
        let mut p = super::parse::MathParser::new(t, &[], pct_scale);
        return p.parse_expr().map(|v| v.val);
    }
    if let Some(pct) = t.strip_suffix('%') {
        let n = pct.trim().parse::<f32>().ok()?;
        Some((n / 100.0) * pct_scale)
    } else {
        t.parse::<f32>().ok()
    }
}

fn parse_alpha_or_none(s: &str) -> Option<f32> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(f32::NAN);
    }
    if t.starts_with("calc(") || t.starts_with("calc ") || t.starts_with('(') {
        let mut p = super::parse::MathParser::new(t, &[], 1.0);
        return p.parse_expr().map(|v| v.val.clamp(0.0, 1.0));
    }
    if let Some(pct) = t.strip_suffix('%') {
        pct.trim().parse::<f32>().map(|n| (n / 100.0).clamp(0.0, 1.0)).ok()
    } else {
        t.parse::<f32>().map(|n| n.clamp(0.0, 1.0)).ok()
    }
}

/// Parses any color expression (including explicit "none" components) into a [`ColorVal`].
pub fn parse_color_val(s: &str) -> Option<ColorVal> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.starts_with("color-mix(") && trimmed.ends_with(')') {
        if let Some(val) = super::parse::parse_color_mix_val(trimmed) {
            return Some(val);
        }
    }

    // Check functional notation with parentheses
    if let Some(paren_idx) = trimmed.find('(') {
        if trimmed.ends_with(')') {
            let inner = trimmed[paren_idx + 1..trimmed.len() - 1].trim();
            if inner.starts_with("from ") {
                if let Some(val) = super::parse::parse_relative_color_val(trimmed) {
                    return Some(val);
                }
            }
            let fn_name = trimmed[..paren_idx].trim().to_ascii_lowercase();
            let inner = &trimmed[paren_idx + 1..trimmed.len() - 1].trim();

            let (channels_part, alpha_part) = split_slash_depth0(inner);

            let parts: Vec<String> = if channels_part.contains(',') {
                super::parse::split_commas_depth0(channels_part)
            } else {
                split_whitespace_depth0(channels_part).into_iter().map(String::from).collect()
            };

            let parse_alpha = |def: f32| -> f32 {
                if let Some(a_str) = alpha_part {
                    parse_alpha_or_none(a_str).unwrap_or(def)
                } else if parts.len() >= 4 {
                    parse_alpha_or_none(&parts[3]).unwrap_or(def)
                } else {
                    def
                }
            };

            match fn_name.as_str() {
                "rgb" | "rgba" => {
                    if parts.len() >= 3 {
                        let r = parse_num_or_pct_or_none(&parts[0], false)?;
                        let g = parse_num_or_pct_or_none(&parts[1], false)?;
                        let b = parse_num_or_pct_or_none(&parts[2], false)?;
                        let r_norm = if r > 1.0 { r / 255.0 } else { r };
                        let g_norm = if g > 1.0 { g / 255.0 } else { g };
                        let b_norm = if b > 1.0 { b / 255.0 } else { b };
                        return Some(ColorVal::new(ColorSpace::Srgb, r_norm, g_norm, b_norm, parse_alpha(1.0)));
                    }
                }
                "hsl" | "hsla" => {
                    if parts.len() >= 3 {
                        let h = parse_angle_or_none(&parts[0])?;
                        let s = parse_num_or_pct_or_none(&parts[1], true)?;
                        let l = parse_num_or_pct_or_none(&parts[2], true)?;
                        return Some(ColorVal::new(ColorSpace::Hsl, h, s, l, parse_alpha(1.0)));
                    }
                }
                "hwb" => {
                    if parts.len() >= 3 {
                        let h = parse_angle_or_none(&parts[0])?;
                        let w = parse_num_or_pct_or_none(&parts[1], true)?;
                        let b = parse_num_or_pct_or_none(&parts[2], true)?;
                        return Some(ColorVal::new(ColorSpace::Hwb, h, w, b, parse_alpha(1.0)));
                    }
                }
                "lab" => {
                    if parts.len() >= 3 {
                        let l = parse_scaled_channel(&parts[0], 100.0)?;
                        let a = parse_scaled_channel(&parts[1], 125.0)?;
                        let b = parse_scaled_channel(&parts[2], 125.0)?;
                        return Some(ColorVal::new(ColorSpace::Lab, l, a, b, parse_alpha(1.0)));
                    }
                }
                "lch" => {
                    if parts.len() >= 3 {
                        let l = parse_scaled_channel(&parts[0], 100.0)?;
                        let c = parse_scaled_channel(&parts[1], 150.0)?;
                        let h = parse_angle_or_none(&parts[2])?;
                        return Some(ColorVal::new(ColorSpace::Lch, l, c, h, parse_alpha(1.0)));
                    }
                }
                "oklab" => {
                    if parts.len() >= 3 {
                        let l = parse_scaled_channel(&parts[0], 1.0)?;
                        let a = parse_scaled_channel(&parts[1], 0.4)?;
                        let b = parse_scaled_channel(&parts[2], 0.4)?;
                        return Some(ColorVal::new(ColorSpace::Oklab, l, a, b, parse_alpha(1.0)));
                    }
                }
                "oklch" => {
                    if parts.len() >= 3 {
                        let l = parse_scaled_channel(&parts[0], 1.0)?;
                        let c = parse_scaled_channel(&parts[1], 0.4)?;
                        let h = parse_angle_or_none(&parts[2])?;
                        return Some(ColorVal::new(ColorSpace::Oklch, l, c, h, parse_alpha(1.0)));
                    }
                }
                "color" => {
                    if parts.len() >= 4 {
                        let space = ColorSpace::parse(&parts[0])?;
                        let c1 = parse_scaled_channel(&parts[1], 1.0)?;
                        let c2 = parse_scaled_channel(&parts[2], 1.0)?;
                        let c3 = parse_scaled_channel(&parts[3], 1.0)?;
                        let a = if let Some(a_str) = alpha_part {
                            parse_alpha_or_none(a_str).unwrap_or(1.0)
                        } else if parts.len() >= 5 {
                            parse_alpha_or_none(&parts[4]).unwrap_or(1.0)
                        } else {
                            1.0
                        };
                        return Some(ColorVal::new(space, c1, c2, c3, a));
                    }
                }
                _ => {}
            }
        }
    }

    // Fallback: parse via lightningcss (for named colors, hex, etc.)
    use lightningcss::traits::Parse;
    use lightningcss::values::color::{CssColor, FloatColor, LABColor, PredefinedColor};

    let parsed = CssColor::parse_string(trimmed).ok()?;
    match parsed {
        CssColor::RGBA(rgba) => Some(ColorVal::new(
            ColorSpace::Srgb,
            rgba.red as f32 / 255.0,
            rgba.green as f32 / 255.0,
            rgba.blue as f32 / 255.0,
            rgba.alpha as f32 / 255.0,
        )),
        CssColor::Float(f) => match *f {
            FloatColor::RGB(rgb) => {
                let r = if rgb.r > 1.0 { rgb.r / 255.0 } else { rgb.r };
                let g = if rgb.g > 1.0 { rgb.g / 255.0 } else { rgb.g };
                let b = if rgb.b > 1.0 { rgb.b / 255.0 } else { rgb.b };
                Some(ColorVal::new(ColorSpace::Srgb, r, g, b, rgb.alpha))
            }
            FloatColor::HSL(hsl) => Some(ColorVal::new(ColorSpace::Hsl, hsl.h, hsl.s, hsl.l, hsl.alpha)),
            FloatColor::HWB(hwb) => Some(ColorVal::new(ColorSpace::Hwb, hwb.h, hwb.w, hwb.b, hwb.alpha)),
        },
        CssColor::LAB(lab) => match *lab {
            LABColor::LAB(l) => Some(ColorVal::new(ColorSpace::Lab, l.l, l.a, l.b, l.alpha)),
            LABColor::LCH(l) => Some(ColorVal::new(ColorSpace::Lch, l.l, l.c, l.h, l.alpha)),
            LABColor::OKLAB(l) => Some(ColorVal::new(ColorSpace::Oklab, l.l, l.a, l.b, l.alpha)),
            LABColor::OKLCH(l) => Some(ColorVal::new(ColorSpace::Oklch, l.l, l.c, l.h, l.alpha)),
        },
        CssColor::Predefined(pred) => match *pred {
            PredefinedColor::DisplayP3(p) => Some(ColorVal::new(ColorSpace::DisplayP3, p.r, p.g, p.b, p.alpha)),
            PredefinedColor::SRGB(p) => Some(ColorVal::new(ColorSpace::Srgb, p.r, p.g, p.b, p.alpha)),
            PredefinedColor::SRGBLinear(p) => Some(ColorVal::new(ColorSpace::SrgbLinear, p.r, p.g, p.b, p.alpha)),
            PredefinedColor::XYZd65(p) => Some(ColorVal::new(ColorSpace::XyzD65, p.x, p.y, p.z, p.alpha)),
            PredefinedColor::XYZd50(p) => Some(ColorVal::new(ColorSpace::XyzD50, p.x, p.y, p.z, p.alpha)),
            PredefinedColor::A98(p) => Some(ColorVal::new(ColorSpace::A98Rgb, p.r, p.g, p.b, p.alpha)),
            PredefinedColor::ProPhoto(p) => Some(ColorVal::new(ColorSpace::ProphotoRgb, p.r, p.g, p.b, p.alpha)),
            PredefinedColor::Rec2020(p) => Some(ColorVal::new(ColorSpace::Rec2020, p.r, p.g, p.b, p.alpha)),
        },
        _ => None,
    }
}
