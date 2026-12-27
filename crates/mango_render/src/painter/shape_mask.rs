use mango_core::{Color, Rect};
use mango_css::values::{BorderStyle, ClipPath, CornerShape, Length};
use mango_paint::{BorderClipGeometry, ClipTextRun, ShapeMaskMode};

use crate::painter::affine::{apply_matrix, invert_matrix, is_identity, transformed_bounds};
use crate::painter::blend::blend_pixel;

/// Offscreen snapshot layer for `DisplayCommand::PushShapeMask` / `PopShapeMask`.
pub(crate) struct ShapeMaskLayer {
    pub(crate) ox: usize,
    pub(crate) oy: usize,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) snapshot: Vec<u32>,
    pub(crate) geometry: Box<BorderClipGeometry>,
    pub(crate) mode: ShapeMaskMode,
    pub(crate) transform: [f32; 6],
}

/// Computes normalized border-radius values per CSS Backgrounds 3 §5.5.
pub(crate) fn normalized_radii(w: f32, h: f32, r: [f32; 4]) -> [f32; 4] {
    if w <= 0.0 || h <= 0.0 {
        return [0.0; 4];
    }
    let mut f = 1.0f32;
    let top = r[0].max(0.0) + r[1].max(0.0);
    let bottom = r[2].max(0.0) + r[3].max(0.0);
    let left = r[0].max(0.0) + r[3].max(0.0);
    let right = r[1].max(0.0) + r[2].max(0.0);
    if top > w && top > 0.0 {
        f = f.min(w / top);
    }
    if bottom > w && bottom > 0.0 {
        f = f.min(w / bottom);
    }
    if left > h && left > 0.0 {
        f = f.min(h / left);
    }
    if right > h && right > 0.0 {
        f = f.min(h / right);
    }
    [
        r[0].max(0.0) * f,
        r[1].max(0.0) * f,
        r[2].max(0.0) * f,
        r[3].max(0.0) * f,
    ]
}

#[inline]
pub(crate) fn sdf_coverage(sd: f32) -> f32 {
    (0.5 - sd).clamp(0.0, 1.0)
}

/// Signed distance to a rounded/superellipse rectangle (<= 0 inside, > 0 outside).
pub(crate) fn rect_corner_sdf(
    px: f32,
    py: f32,
    rect: Rect,
    rx: [f32; 4],
    ry: [f32; 4],
    corner_shapes: [CornerShape; 4],
) -> f32 {
    let x0 = rect.x();
    let y0 = rect.y();
    let x1 = x0 + rect.width();
    let y1 = y0 + rect.height();
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return (x0 - px).max(px - x1).max((y0 - py).max(py - y1)).max(1.0);
    }
    if px < x0 || px > x1 || py < y0 || py > y1 {
        let dx = (x0 - px).max(px - x1).max(0.0);
        let dy = (y0 - py).max(py - y1).max(0.0);
        return dx.hypot(dy);
    }

    // Check which corner quadrant `(px, py)` falls in.
    let corner = if rx[0] > 0.0 && ry[0] > 0.0 && px < x0 + rx[0] && py < y0 + ry[0] {
        Some((
            x0 + rx[0] - px,
            y0 + ry[0] - py,
            rx[0],
            ry[0],
            corner_shapes[0],
        ))
    } else if rx[1] > 0.0 && ry[1] > 0.0 && px > x1 - rx[1] && py < y0 + ry[1] {
        Some((
            px - (x1 - rx[1]),
            y0 + ry[1] - py,
            rx[1],
            ry[1],
            corner_shapes[1],
        ))
    } else if rx[2] > 0.0 && ry[2] > 0.0 && px > x1 - rx[2] && py > y1 - ry[2] {
        Some((
            px - (x1 - rx[2]),
            py - (y1 - ry[2]),
            rx[2],
            ry[2],
            corner_shapes[2],
        ))
    } else if rx[3] > 0.0 && ry[3] > 0.0 && px < x0 + rx[3] && py > y1 - ry[3] {
        Some((
            x0 + rx[3] - px,
            py - (y1 - ry[3]),
            rx[3],
            ry[3],
            corner_shapes[3],
        ))
    } else {
        None
    };

    let Some((dx, dy, crx, cry, shape)) = corner else {
        return -((px - x0).min(x1 - px).min(py - y0).min(y1 - py));
    };

    let a = (dx / crx).max(0.0);
    let b = (dy / cry).max(0.0);
    let p = shape.exponent();
    if matches!(shape, CornerShape::Notch) || p <= 0.0 {
        return a.min(b) * crx.min(cry);
    }
    if p.is_infinite() {
        return ((a - 1.0) * crx).max((b - 1.0) * cry);
    }
    if (p - 1.0).abs() < 1e-4 {
        return (a + b - 1.0) / (1.0 / crx).hypot(1.0 / cry);
    }
    if (p - 2.0).abs() < 1e-4 {
        let h = a.hypot(b);
        let grad = (a / crx).hypot(b / cry).max(1.0 / crx.max(cry));
        return (h - 1.0) / grad;
    }

    let val = a.powf(p) + b.powf(p) - 1.0;
    if p < 1.0 && (a < 1e-3 || b < 1e-3) {
        let on_edge = if a < 1e-3 {
            (b - 1.0) * cry
        } else {
            (a - 1.0) * crx
        };
        return on_edge.min(0.0);
    }
    let eps_a = 0.25 / crx;
    let eps_b = 0.25 / cry;
    let df_da = ((a + eps_a).powf(p) - (a - eps_a).max(0.0).powf(p)) / (2.0 * eps_a * crx);
    let df_db = ((b + eps_b).powf(p) - (b - eps_b).max(0.0).powf(p)) / (2.0 * eps_b * cry);
    let grad = df_da.hypot(df_db).max(1e-4 / crx.min(cry));
    val / grad
}

#[inline]
fn resolve_len_axis(len: Length, axis: f32) -> f32 {
    match len {
        Length::Percent(p) => (p / 100.0) * axis,
        _ => len.to_px_with_viewport(16.0, 16.0, axis, axis),
    }
}

/// Signed distance from `(px, py)` to a CSS `<basic-shape>` evaluated against `ref_rect`.
pub(crate) fn basic_shape_sdf(px: f32, py: f32, shape: &ClipPath, r: Rect) -> f32 {
    match shape {
        ClipPath::Inset {
            top,
            right,
            bottom,
            left,
            round,
        } => {
            let t = resolve_len_axis(*top, r.height());
            let rt = resolve_len_axis(*right, r.width());
            let b = resolve_len_axis(*bottom, r.height());
            let l = resolve_len_axis(*left, r.width());
            let ir = Rect::new(
                r.x() + l,
                r.y() + t,
                (r.width() - l - rt).max(0.0),
                (r.height() - t - b).max(0.0),
            );
            let radii = if let Some(rd) = round {
                let raw = [
                    resolve_len_axis(rd[0], ir.width()),
                    resolve_len_axis(rd[1], ir.width()),
                    resolve_len_axis(rd[2], ir.width()),
                    resolve_len_axis(rd[3], ir.width()),
                ];
                normalized_radii(ir.width(), ir.height(), raw)
            } else {
                [0.0; 4]
            };
            rect_corner_sdf(px, py, ir, radii, radii, [CornerShape::Round; 4])
        }
        ClipPath::Circle {
            radius,
            center_x,
            center_y,
        } => {
            let cx = r.x() + resolve_len_axis(*center_x, r.width());
            let cy = r.y() + resolve_len_axis(*center_y, r.height());
            let rad = match *radius {
                Length::Percent(p) => {
                    (p / 100.0) * (r.width().hypot(r.height()) / std::f32::consts::SQRT_2)
                }
                other => other.to_px_with_viewport(16.0, 16.0, r.width(), r.height()),
            }
            .max(0.0);
            (px - cx).hypot(py - cy) - rad
        }
        ClipPath::Ellipse {
            radius_x,
            radius_y,
            center_x,
            center_y,
        } => {
            let cx = r.x() + resolve_len_axis(*center_x, r.width());
            let cy = r.y() + resolve_len_axis(*center_y, r.height());
            let rx = resolve_len_axis(*radius_x, r.width()).max(0.001);
            let ry = resolve_len_axis(*radius_y, r.height()).max(0.001);
            let nx = (px - cx) / rx;
            let ny = (py - cy) / ry;
            let h = nx.hypot(ny);
            if h <= 1e-6 {
                return -rx.min(ry);
            }
            let grad = (nx / rx).hypot(ny / ry).max(1e-4 / rx.min(ry));
            (h - 1.0) / grad
        }
        ClipPath::Polygon(pts) => polygon_sdf(px, py, pts, r),
        ClipPath::None | ClipPath::Url(_) => -1e6,
    }
}

fn polygon_sdf(px: f32, py: f32, pts: &[(Length, Length)], r: Rect) -> f32 {
    if pts.len() < 3 {
        return 1e6;
    }
    let n = pts.len();
    let vx = |i: usize| r.x() + resolve_len_axis(pts[i].0, r.width());
    let vy = |i: usize| r.y() + resolve_len_axis(pts[i].1, r.height());

    let mut min_d2 = f32::INFINITY;
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let ax = vx(j);
        let ay = vy(j);
        let bx = vx(i);
        let by = vy(i);
        let ex = bx - ax;
        let ey = by - ay;
        let len2 = ex * ex + ey * ey;
        let t = if len2 > 1e-6 {
            (((px - ax) * ex + (py - ay) * ey) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dx = px - (ax + t * ex);
        let dy = py - (ay + t * ey);
        min_d2 = min_d2.min(dx * dx + dy * dy);

        if ((ay > py) != (by > py)) && (px < (bx - ax) * (py - ay) / (by - ay) + ax) {
            inside = !inside;
        }
        j = i;
    }
    let d = min_d2.sqrt();
    if inside { -d } else { d }
}

/// Returns inner `(rx, ry)` radii for the padding box per CSS Borders 3/4.
#[inline]
fn inner_corner_radii(g: &BorderClipGeometry, outer_r: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    let wt = g.widths.top.max(0.0);
    let wr = g.widths.right.max(0.0);
    let wb = g.widths.bottom.max(0.0);
    let wl = g.widths.left.max(0.0);
    let irx = [
        (outer_r[0] - wl).max(0.0),
        (outer_r[1] - wr).max(0.0),
        (outer_r[2] - wr).max(0.0),
        (outer_r[3] - wl).max(0.0),
    ];
    let iry = [
        (outer_r[0] - wt).max(0.0),
        (outer_r[1] - wt).max(0.0),
        (outer_r[2] - wb).max(0.0),
        (outer_r[3] - wb).max(0.0),
    ];
    (irx, iry)
}

/// Determines which border side `(0=top, 1=right, 2=bottom, 3=left)` owns `(px, py)`.
fn border_side_at(px: f32, py: f32, g: &BorderClipGeometry) -> usize {
    let b = g.border_box;
    let d_top = py - b.y();
    let d_bottom = b.bottom() - py;
    let d_left = px - b.x();
    let d_right = b.right() - px;

    let norm = |dist: f32, w: f32| -> f32 { if w > 0.01 { dist / w } else { f32::INFINITY } };
    let n = [
        norm(d_top, g.widths.top),
        norm(d_right, g.widths.right),
        norm(d_bottom, g.widths.bottom),
        norm(d_left, g.widths.left),
    ];
    let mut best = 0usize;
    for idx in 1..4 {
        if n[idx] < n[best] {
            best = idx;
        }
    }
    best
}

/// Computes pixel coverage `[0..1]` for the element's `border-style` on the ring.
fn styled_ring_coverage(
    px: f32,
    py: f32,
    g: &BorderClipGeometry,
    d_out: f32,
    d_in: f32,
) -> (f32, usize) {
    let side = border_side_at(px, py, g);
    let st = g.styles[side];
    let w = match side {
        0 => g.widths.top,
        1 => g.widths.right,
        2 => g.widths.bottom,
        _ => g.widths.left,
    };
    if w <= 0.0 || matches!(st, BorderStyle::None | BorderStyle::Hidden) {
        return (0.0, side);
    }

    let sd_ring = d_out.max(-d_in);
    let ring_cov = sdf_coverage(sd_ring);
    if ring_cov <= 0.0 {
        return (0.0, side);
    }

    match st {
        BorderStyle::None | BorderStyle::Hidden => (0.0, side),
        BorderStyle::Double => {
            let a_out = (-d_out).max(0.0);
            let a_in = d_in.max(0.0);
            let thick = (a_out + a_in).max(w);
            let band = thick / 3.0;
            let cov = sdf_coverage(a_out - band).max(sdf_coverage(a_in - band));
            ((ring_cov * cov).clamp(0.0, 1.0), side)
        }
        BorderStyle::Dashed => {
            let coord = match side {
                0 | 2 => px - g.border_box.x(),
                _ => py - g.border_box.y(),
            };
            let span = match side {
                0 | 2 => g.border_box.width(),
                _ => g.border_box.height(),
            };
            let dash = (w * 3.0).max(2.0);
            let gap = (w * 2.0).max(2.0);
            let period = dash + gap;
            let pos = if coord < dash || coord > span - dash {
                0.0
            } else {
                coord.rem_euclid(period)
            };
            let sd_dash = (pos - dash).min(period - pos - 0.5);
            let cov = if pos <= dash {
                sdf_coverage(pos - dash)
            } else {
                sdf_coverage(period - pos)
            }
            .max(if sd_dash < -0.5 { 1.0 } else { 0.0 });
            ((ring_cov * cov).clamp(0.0, 1.0), side)
        }
        BorderStyle::Dotted => {
            let r = (w * 0.5).max(0.5);
            let pitch = (w * 2.0).max(2.0);
            let (coord, cross, center_cross) = match side {
                0 => (px - g.border_box.x(), py, g.border_box.y() + w * 0.5),
                2 => (px - g.border_box.x(), py, g.border_box.bottom() - w * 0.5),
                1 => (py - g.border_box.y(), px, g.border_box.right() - w * 0.5),
                _ => (py - g.border_box.y(), px, g.border_box.x() + w * 0.5),
            };
            let k = ((coord - r) / pitch).round().max(0.0);
            let cx = r + k * pitch;
            let dist = (coord - cx).hypot(cross - center_cross) - r;
            ((ring_cov * sdf_coverage(dist)).clamp(0.0, 1.0), side)
        }
        BorderStyle::Solid
        | BorderStyle::Inset
        | BorderStyle::Outset
        | BorderStyle::Groove
        | BorderStyle::Ridge
        | BorderStyle::Auto => (ring_cov, side),
    }
}

/// Evaluates inset stroke SDF `(d_outer, d_inner)` with mitered square corners when `round` is absent.
fn inset_stroke_sdf(
    px: f32,
    py: f32,
    shape: &ClipPath,
    out_rect: Rect,
    half_w: f32,
) -> Option<(f32, f32)> {
    let ClipPath::Inset {
        top,
        right,
        bottom,
        left,
        round,
    } = shape
    else {
        return None;
    };
    let t = resolve_len_axis(*top, out_rect.height());
    let rt = resolve_len_axis(*right, out_rect.width());
    let b = resolve_len_axis(*bottom, out_rect.height());
    let l = resolve_len_axis(*left, out_rect.width());
    let ir = Rect::new(
        out_rect.x() + l,
        out_rect.y() + t,
        (out_rect.width() - l - rt).max(0.0),
        (out_rect.height() - t - b).max(0.0),
    );
    let base_rad = if let Some(rd) = round {
        let raw = [
            resolve_len_axis(rd[0], ir.width()),
            resolve_len_axis(rd[1], ir.width()),
            resolve_len_axis(rd[2], ir.width()),
            resolve_len_axis(rd[3], ir.width()),
        ];
        normalized_radii(ir.width(), ir.height(), raw)
    } else {
        [0.0; 4]
    };
    let outer_box = Rect::new(
        ir.x() - half_w,
        ir.y() - half_w,
        (ir.width() + 2.0 * half_w).max(0.0),
        (ir.height() + 2.0 * half_w).max(0.0),
    );
    let inner_box = Rect::new(
        ir.x() + half_w,
        ir.y() + half_w,
        (ir.width() - 2.0 * half_w).max(0.0),
        (ir.height() - 2.0 * half_w).max(0.0),
    );
    let out_rad = base_rad.map(|r| if r > 0.0 { r + half_w } else { 0.0 });
    let in_rad = base_rad.map(|r| (r - half_w).max(0.0));
    let d_outer = rect_corner_sdf(px, py, outer_box, out_rad, out_rad, [CornerShape::Round; 4]);
    let d_inner = rect_corner_sdf(px, py, inner_box, in_rad, in_rad, [CornerShape::Round; 4]);
    Some((d_outer, d_inner))
}

/// Evaluates border-area / border-stroke pixel coverage `[0..1]` and owning side `[0..3]`.
pub(crate) fn border_ring_coverage(px: f32, py: f32, g: &BorderClipGeometry) -> (f32, usize) {
    if let Some(bs) = &g.border_shape {
        let out_rect = g.resolve_geometry_box(bs.outer_box);
        let sd = if let Some(inner) = &bs.inner {
            let d_out = basic_shape_sdf(px, py, &bs.outer, out_rect);
            let in_rect = g.resolve_geometry_box(bs.inner_box);
            let d_in = basic_shape_sdf(px, py, inner, in_rect);
            d_out.max(-d_in)
        } else {
            let half_w = g.border_shape_stroke_width() * 0.5;
            if half_w <= 0.0 {
                return (0.0, 0);
            }
            if let Some((d_outer, d_inner)) = inset_stroke_sdf(px, py, &bs.outer, out_rect, half_w)
            {
                d_outer.max(-d_inner)
            } else {
                let d_out = basic_shape_sdf(px, py, &bs.outer, out_rect);
                d_out.abs() - half_w
            }
        };
        let side = border_side_at(px, py, g);
        return (sdf_coverage(sd), side);
    }

    let outer_r = normalized_radii(g.border_box.width(), g.border_box.height(), g.radii);
    let (irx, iry) = inner_corner_radii(g, outer_r);
    let d_out = rect_corner_sdf(px, py, g.border_box, outer_r, outer_r, g.corner_shapes);
    let d_in = rect_corner_sdf(px, py, g.padding_box, irx, iry, g.corner_shapes);
    styled_ring_coverage(px, py, g, d_out, d_in)
}

/// Evaluates region SDF coverage `[0..1]` for [`ShapeMaskMode`] (other than union-text).
pub(crate) fn mode_coverage(px: f32, py: f32, g: &BorderClipGeometry, mode: &ShapeMaskMode) -> f32 {
    if let Some(bs) = &g.border_shape {
        let out_rect = g.resolve_geometry_box(bs.outer_box);
        return match mode {
            ShapeMaskMode::BorderArea | ShapeMaskMode::BorderAreaUnionText { .. } => {
                border_ring_coverage(px, py, g).0
            }
            ShapeMaskMode::BorderShapeOuter => {
                sdf_coverage(basic_shape_sdf(px, py, &bs.outer, out_rect))
            }
            ShapeMaskMode::BorderBox => {
                if bs.inner.is_some() {
                    sdf_coverage(basic_shape_sdf(px, py, &bs.outer, out_rect))
                } else {
                    let half_w = g.border_shape_stroke_width() * 0.5;
                    if let Some((d_outer, _)) =
                        inset_stroke_sdf(px, py, &bs.outer, out_rect, half_w)
                    {
                        sdf_coverage(d_outer)
                    } else {
                        sdf_coverage(basic_shape_sdf(px, py, &bs.outer, out_rect) - half_w)
                    }
                }
            }
            ShapeMaskMode::PaddingBox | ShapeMaskMode::ContentBox => {
                if let Some(inner) = &bs.inner {
                    let in_rect = g.resolve_geometry_box(bs.inner_box);
                    sdf_coverage(basic_shape_sdf(px, py, inner, in_rect))
                } else {
                    let half_w = g.border_shape_stroke_width() * 0.5;
                    if let Some((_, d_inner)) =
                        inset_stroke_sdf(px, py, &bs.outer, out_rect, half_w)
                    {
                        sdf_coverage(d_inner)
                    } else {
                        sdf_coverage(basic_shape_sdf(px, py, &bs.outer, out_rect) + half_w)
                    }
                }
            }
        };
    }

    let outer_r = normalized_radii(g.border_box.width(), g.border_box.height(), g.radii);
    match mode {
        ShapeMaskMode::BorderBox | ShapeMaskMode::BorderShapeOuter => {
            let sd = rect_corner_sdf(px, py, g.border_box, outer_r, outer_r, g.corner_shapes);
            sdf_coverage(sd)
        }
        ShapeMaskMode::PaddingBox => {
            let (irx, iry) = inner_corner_radii(g, outer_r);
            let sd = rect_corner_sdf(px, py, g.padding_box, irx, iry, g.corner_shapes);
            sdf_coverage(sd)
        }
        ShapeMaskMode::ContentBox => {
            let (irx, iry) = inner_corner_radii(g, outer_r);
            let pl = (g.content_box.x() - g.padding_box.x()).max(0.0);
            let pr = (g.padding_box.right() - g.content_box.right()).max(0.0);
            let pt = (g.content_box.y() - g.padding_box.y()).max(0.0);
            let pb = (g.padding_box.bottom() - g.content_box.bottom()).max(0.0);
            let crx = [
                (irx[0] - pl).max(0.0),
                (irx[1] - pr).max(0.0),
                (irx[2] - pr).max(0.0),
                (irx[3] - pl).max(0.0),
            ];
            let cry = [
                (iry[0] - pt).max(0.0),
                (iry[1] - pt).max(0.0),
                (iry[2] - pb).max(0.0),
                (iry[3] - pb).max(0.0),
            ];
            let sd = rect_corner_sdf(px, py, g.content_box, crx, cry, g.corner_shapes);
            sdf_coverage(sd)
        }
        ShapeMaskMode::BorderArea | ShapeMaskMode::BorderAreaUnionText { .. } => {
            border_ring_coverage(px, py, g).0
        }
    }
}

#[inline]
fn shade_3d(c: Color, factor: f32) -> Color {
    let adj = |v: u8| -> u8 {
        if factor < 1.0 {
            ((v as f32 * factor).round()).clamp(0.0, 255.0) as u8
        } else {
            (v as f32 + (255.0 - v as f32) * (factor - 1.0))
                .round()
                .clamp(0.0, 255.0) as u8
        }
    };
    Color::rgba(adj(c.r), adj(c.g), adj(c.b), c.a)
}

/// Paints a styled border (dashed, dotted, double, 3D inset/outset/groove/ridge,
/// `corner-shape`, or `border-shape`) into `buffer`.
pub(crate) fn paint_styled_border(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    g: &BorderClipGeometry,
    side_colors: [Color; 4],
    clip: Rect,
    transform: [f32; 6],
) {
    let raw_bounds = g.mask_bounds();
    let bounds = if is_identity(transform) {
        raw_bounds
    } else {
        transformed_bounds(&raw_bounds, transform)
    };
    let inv_transform = if is_identity(transform) {
        None
    } else {
        match invert_matrix(transform) {
            Some(inv) => Some(inv),
            None => return,
        }
    };
    let min_x = (bounds.x().floor() as i32)
        .max(clip.x().floor() as i32)
        .max(0);
    let min_y = (bounds.y().floor() as i32)
        .max(clip.y().floor() as i32)
        .max(0);
    let max_x = (bounds.right().ceil() as i32)
        .min(clip.right().ceil() as i32)
        .min(buf_width as i32);
    let max_y = (bounds.bottom().ceil() as i32)
        .min(clip.bottom().ceil() as i32)
        .min(buf_height as i32);

    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let bw = buf_width as usize;
    for py_i in min_y..max_y {
        let py = py_i as f32 + 0.5;
        let row_off = py_i as usize * bw;
        for px_i in min_x..max_x {
            let px = px_i as f32 + 0.5;
            if px < clip.x() || px >= clip.right() || py < clip.y() || py >= clip.bottom() {
                continue;
            }
            let (lx, ly) = match inv_transform {
                Some(inv) => apply_matrix(inv, px, py),
                None => (px, py),
            };
            let (cov, side) = border_ring_coverage(lx, ly, g);
            if cov <= 0.001 {
                continue;
            }
            let base = side_colors[side];
            if base.a == 0 {
                continue;
            }
            let st = g.styles[side];
            let shaded = match st {
                BorderStyle::Inset => {
                    if side == 0 || side == 3 {
                        shade_3d(base, 0.6)
                    } else {
                        shade_3d(base, 1.35)
                    }
                }
                BorderStyle::Outset => {
                    if side == 0 || side == 3 {
                        shade_3d(base, 1.35)
                    } else {
                        shade_3d(base, 0.6)
                    }
                }
                _ => base,
            };
            let eff_a = ((shaded.a as f32 * cov).round() as u32).clamp(0, 255) as u8;
            if eff_a == 0 {
                continue;
            }
            let fg = Color::rgba(shaded.r, shaded.g, shaded.b, eff_a);
            let idx = row_off + px_i as usize;
            buffer[idx] = blend_pixel(fg, buffer[idx]);
        }
    }
}

#[inline]
fn lerp_rgb(bg: u32, fg: u32, t: f32) -> u32 {
    let a = (t * 255.0).round().clamp(0.0, 255.0) as u32;
    let inv = 255 - a;
    let br = (bg >> 16) & 0xFF;
    let bgg = (bg >> 8) & 0xFF;
    let bb = bg & 0xFF;
    let fr = (fg >> 16) & 0xFF;
    let fgg = (fg >> 8) & 0xFF;
    let fb = fg & 0xFF;
    let r = (fr * a + br * inv + 127) / 255;
    let g = (fgg * a + bgg * inv + 127) / 255;
    let b = (fb * a + bb * inv + 127) / 255;
    (r << 16) | (g << 8) | b
}

/// Restores pixels in `buffer` outside [`ShapeMaskLayer`]'s mask region using the pre-mask snapshot.
pub(crate) fn restore_outside_shape_mask(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    layer: &ShapeMaskLayer,
    clip: Rect,
) {
    let pw = buf_width as usize;
    let ph = buf_height as usize;
    let inv_transform = if is_identity(layer.transform) {
        None
    } else {
        match invert_matrix(layer.transform) {
            Some(inv) => Some(inv),
            None => return,
        }
    };

    // For `border-area text`, rasterize all descendant text glyphs into an alpha mask.
    let text_alpha: Option<Vec<u8>> = match &layer.mode {
        ShapeMaskMode::BorderAreaUnionText { runs } => Some(rasterize_text_union_mask(
            runs,
            layer.ox,
            layer.oy,
            layer.width,
            layer.height,
            layer.transform,
        )),
        _ => None,
    };

    for ly in 0..layer.height {
        let py_i = layer.oy + ly;
        if py_i >= ph {
            continue;
        }
        let py = py_i as f32 + 0.5;
        if py < clip.y() || py >= clip.bottom() {
            continue;
        }
        for lx in 0..layer.width {
            let px_i = layer.ox + lx;
            if px_i >= pw {
                continue;
            }
            let px = px_i as f32 + 0.5;
            if px < clip.x() || px >= clip.right() {
                continue;
            }
            let p_idx = py_i * pw + px_i;
            let snap_px = layer.snapshot[ly * layer.width + lx];
            let drawn_px = buffer[p_idx];
            if snap_px == drawn_px {
                continue;
            }
            let (gx, gy) = match inv_transform {
                Some(inv) => apply_matrix(inv, px, py),
                None => (px, py),
            };
            let mut cov = mode_coverage(gx, gy, &layer.geometry, &layer.mode);
            if let Some(tmask) = &text_alpha {
                let ta = tmask[ly * layer.width + lx] as f32 / 255.0;
                cov = cov.max(ta);
            }
            if cov <= 0.001 {
                buffer[p_idx] = snap_px;
            } else if cov < 0.999 {
                buffer[p_idx] = lerp_rgb(snap_px, drawn_px, cov);
            }
        }
    }
}

fn rasterize_text_union_mask(
    runs: &[ClipTextRun],
    ox: usize,
    oy: usize,
    width: usize,
    height: usize,
    transform: [f32; 6],
) -> Vec<u8> {
    let mut alpha = vec![0u8; width * height];
    let fm = crate::font::font_manager();
    let clip_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut run_buf = vec![0u32; width * height];
    for run in runs {
        run_buf.fill(0);
        let (sx, sy) = if is_identity(transform) {
            (run.x, run.y)
        } else {
            apply_matrix(transform, run.x, run.y)
        };
        let rel_x = (sx - ox as f32).round() as i32;
        let rel_y = (sy - oy as f32).round() as i32;
        fm.rasterize_text_rgba_clipped(
            &mut run_buf,
            width as u32,
            height as u32,
            rel_x,
            rel_y,
            &run.text,
            Color::WHITE,
            run.font_size,
            run.weight,
            run.family,
            run.style,
            run.letter_spacing,
            clip_rect,
        );
        for (dst, &px) in alpha.iter_mut().zip(run_buf.iter()) {
            let a = ((px >> 24) & 0xFF) as u8;
            if a > *dst {
                *dst = a;
            }
        }
    }
    alpha
}
