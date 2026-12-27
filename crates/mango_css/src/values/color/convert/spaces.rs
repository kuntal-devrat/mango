use super::*;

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
            let h = if (a_nan && b_val == 0.0) || (b_nan && a_val == 0.0) || c < 0.02 {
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
            let h = if (a_nan && b_val == 0.0) || (b_nan && a_val == 0.0) || c < 0.0001 {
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
            let h = if color.c1.is_nan() {
                f32::NAN
            } else {
                color.c1
            };
            if color.c2.is_nan() && color.c3.is_nan() {
                return ColorVal::new(ColorSpace::Hwb, f32::NAN, f32::NAN, f32::NAN, color.alpha);
            }
            let s = if color.c2.is_nan() {
                0.0
            } else {
                color.c2 as f64
            };
            let l = if color.c3.is_nan() {
                0.0
            } else {
                color.c3 as f64
            };
            let (r, g, b) = hsl_to_srgb(if h.is_nan() { 0.0 } else { h as f64 }, s, l);
            let (_, w, bk) = srgb_to_hwb(r, g, b);
            let is_achromatic =
                color.c2.is_nan() || s <= 0.01 || (r - g).abs() < 1e-4 && (g - b).abs() < 1e-4;
            let out_h = if is_achromatic || h.is_nan() {
                f32::NAN
            } else {
                h
            };
            return ColorVal::new(
                ColorSpace::Hwb,
                out_h,
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    w as f32
                },
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    bk as f32
                },
                color.alpha,
            );
        }
        (ColorSpace::Hwb, ColorSpace::Hsl) => {
            let h = if color.c1.is_nan() {
                f32::NAN
            } else {
                color.c1
            };
            if color.c2.is_nan() && color.c3.is_nan() {
                return ColorVal::new(ColorSpace::Hsl, h, f32::NAN, f32::NAN, color.alpha);
            }
            let w = if color.c2.is_nan() {
                0.0
            } else {
                color.c2 as f64
            };
            let bk = if color.c3.is_nan() {
                0.0
            } else {
                color.c3 as f64
            };
            let (r, g, b) = hwb_to_srgb(if h.is_nan() { 0.0 } else { h as f64 }, w, bk);
            let (_, s, l) = srgb_to_hsl(r, g, b);
            let is_achromatic = (w + bk) >= 99.99;
            let out_h = if is_achromatic || h.is_nan() {
                f32::NAN
            } else {
                h
            };
            return ColorVal::new(
                ColorSpace::Hsl,
                out_h,
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    s as f32
                },
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    l as f32
                },
                color.alpha,
            );
        }
        (ColorSpace::Hsl, ColorSpace::Srgb) => {
            let h = if color.c1.is_nan() {
                0.0
            } else {
                color.c1 as f64
            };
            let s = if color.c2.is_nan() {
                0.0
            } else {
                color.c2 as f64
            };
            let l = if color.c3.is_nan() {
                0.0
            } else {
                color.c3 as f64
            };
            let (r, g, b) = hsl_to_srgb(h, s, l);
            return ColorVal::new(
                ColorSpace::Srgb,
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    r as f32
                },
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    g as f32
                },
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    b as f32
                },
                color.alpha,
            );
        }
        (ColorSpace::Hwb, ColorSpace::Srgb) => {
            let h = if color.c1.is_nan() {
                0.0
            } else {
                color.c1 as f64
            };
            let w = if color.c2.is_nan() {
                0.0
            } else {
                color.c2 as f64
            };
            let bk = if color.c3.is_nan() {
                0.0
            } else {
                color.c3 as f64
            };
            let (r, g, b) = hwb_to_srgb(h, w, bk);
            return ColorVal::new(
                ColorSpace::Srgb,
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    r as f32
                },
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    g as f32
                },
                if color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    b as f32
                },
                color.alpha,
            );
        }

        (ColorSpace::Srgb, ColorSpace::Hsl) => {
            let (h, s, l) = srgb_to_hsl(
                if color.c1.is_nan() {
                    0.0
                } else {
                    color.c1 as f64
                },
                if color.c2.is_nan() {
                    0.0
                } else {
                    color.c2 as f64
                },
                if color.c3.is_nan() {
                    0.0
                } else {
                    color.c3 as f64
                },
            );
            return ColorVal::new(
                ColorSpace::Hsl,
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    h as f32
                },
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    s as f32
                },
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    l as f32
                },
                color.alpha,
            );
        }
        (ColorSpace::Srgb, ColorSpace::Hwb) => {
            let (h, w, bk) = srgb_to_hwb(
                if color.c1.is_nan() {
                    0.0
                } else {
                    color.c1 as f64
                },
                if color.c2.is_nan() {
                    0.0
                } else {
                    color.c2 as f64
                },
                if color.c3.is_nan() {
                    0.0
                } else {
                    color.c3 as f64
                },
            );
            return ColorVal::new(
                ColorSpace::Hwb,
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    h as f32
                },
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    w as f32
                },
                if color.c1.is_nan() && color.c2.is_nan() && color.c3.is_nan() {
                    f32::NAN
                } else {
                    bk as f32
                },
                color.alpha,
            );
        }

        _ => {}
    }

    // Step A: Convert input to XYZ D65
    let c1 = if color.c1.is_nan() {
        0.0
    } else {
        color.c1 as f64
    };
    let c2 = if color.c2.is_nan() {
        0.0
    } else {
        color.c2 as f64
    };
    let c3 = if color.c3.is_nan() {
        0.0
    } else {
        color.c3 as f64
    };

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
        ColorSpace::Srgb
        | ColorSpace::SrgbLinear
        | ColorSpace::DisplayP3
        | ColorSpace::DisplayP3Linear => (c1 - c2).abs() < 1e-4 && (c2 - c3).abs() < 1e-4,
        ColorSpace::Hsl => {
            color.c2.is_nan()
                || color.c2 <= 0.01
                || (color.c3 - 100.0).abs() < 0.01
                || color.c3 <= 0.01
        }
        ColorSpace::Hwb => color.c2 + color.c3 >= 99.99,
        ColorSpace::Lab | ColorSpace::Oklab => color.c2.hypot(color.c3) < 1e-4,
        ColorSpace::Lch | ColorSpace::Oklch => color.c2 < 1e-4,
        _ => (x65 - y65).abs() < 1e-4 && (y65 - z65).abs() < 1e-4,
    };

    // Step B: Convert XYZ D65 to target space
    let (mut out1, mut out2, mut out3) = match target {
        ColorSpace::Srgb => {
            let (r_lin, g_lin, b_lin) = xyz_d65_to_linear_srgb(x65, y65, z65);
            (
                linear_to_srgb(r_lin),
                linear_to_srgb(g_lin),
                linear_to_srgb(b_lin),
            )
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
            let (r, g, b) = (
                linear_to_srgb(r_lin),
                linear_to_srgb(g_lin),
                linear_to_srgb(b_lin),
            );
            let (h, s, l) = srgb_to_hsl(r, g, b);
            if is_achromatic {
                (f64::NAN, 0.0, l)
            } else {
                (h, s, l)
            }
        }
        ColorSpace::Hwb => {
            let (r_lin, g_lin, b_lin) = xyz_d65_to_linear_srgb(x65, y65, z65);
            let (r, g, b) = (
                linear_to_srgb(r_lin),
                linear_to_srgb(g_lin),
                linear_to_srgb(b_lin),
            );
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
        ColorSpace::Lab | ColorSpace::Lch | ColorSpace::Oklab | ColorSpace::Oklch => {
            color.c1.is_nan()
        }
        ColorSpace::Hsl => color.c3.is_nan(),
        ColorSpace::Hwb => color.c2.is_nan() && color.c3.is_nan(),
        _ => false,
    };
    if is_src_lightness_nan {
        match target {
            ColorSpace::Lab | ColorSpace::Lch | ColorSpace::Oklab | ColorSpace::Oklch => {
                out1 = f64::NAN
            }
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
    if matches!(
        (color.space, target),
        (ColorSpace::Oklab, ColorSpace::Lab) | (ColorSpace::Lab, ColorSpace::Oklab)
    ) {
        if color.c1.is_nan() {
            out1 = f64::NAN;
        }
        if color.c2.is_nan() {
            out2 = f64::NAN;
        }
        if color.c3.is_nan() {
            out3 = f64::NAN;
        }
    }

    // Preserve missing channels between 3-component spaces (srgb, display-p3, xyz, etc.)
    if matches!(
        color.space,
        ColorSpace::Srgb
            | ColorSpace::SrgbLinear
            | ColorSpace::DisplayP3
            | ColorSpace::DisplayP3Linear
            | ColorSpace::XyzD65
            | ColorSpace::XyzD50
    ) && matches!(
        target,
        ColorSpace::Srgb
            | ColorSpace::SrgbLinear
            | ColorSpace::DisplayP3
            | ColorSpace::DisplayP3Linear
            | ColorSpace::XyzD65
            | ColorSpace::XyzD50
    ) {
        if color.c1.is_nan() {
            out1 = f64::NAN;
        }
        if color.c2.is_nan() {
            out2 = f64::NAN;
        }
        if color.c3.is_nan() {
            out3 = f64::NAN;
        }
    }

    ColorVal::new(target, out1 as f32, out2 as f32, out3 as f32, color.alpha)
}
