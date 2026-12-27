//! 2D geometry, affine transformations, and hit testing for display lists and boxes.

use mango_core::Rect;
use mango_css::values::{ClipPath, Length};

/// Normalizes corner radii according to CSS Backgrounds and Borders Level 3 § 5.5:
/// when the sum of adjacent radii exceeds the box edge length, all radii are
/// reduced by the same factor so they do not overlap.
#[inline]
pub fn normalize_radii(w: f32, h: f32, r: [f32; 4]) -> [f32; 4] {
    let mut scale = 1.0f32;
    let top = r[0] + r[1];
    if top > w && top > 0.0 {
        scale = scale.min(w / top);
    }
    let bottom = r[2] + r[3];
    if bottom > w && bottom > 0.0 {
        scale = scale.min(w / bottom);
    }
    let left = r[3] + r[0];
    if left > h && left > 0.0 {
        scale = scale.min(h / left);
    }
    let right = r[1] + r[2];
    if right > h && right > 0.0 {
        scale = scale.min(h / right);
    }
    [r[0] * scale, r[1] * scale, r[2] * scale, r[3] * scale]
}

/// Evaluates the signed distance field (SDF) of a point (fx, fy) relative to a rounded rectangle.
/// Negative distance is inside, zero is boundary, positive is outside.
pub fn sdf_rounded_rect(fx: f32, fy: f32, rect: &Rect, radii: [f32; 4]) -> f32 {
    let rx = rect.x();
    let ry = rect.y();
    let rw = rect.width();
    let rh = rect.height();
    if rw <= 0.0 || rh <= 0.0 {
        return 1e6;
    }
    let n = normalize_radii(rw, rh, radii);
    let r_tl = n[0];
    let r_tr = n[1];
    let r_br = n[2];
    let r_bl = n[3];

    let mid_x = rx + rw * 0.5;
    let mid_y = ry + rh * 0.5;

    if fx < mid_x {
        if fy < mid_y {
            // Top-left quadrant
            let dx = (rx + r_tl) - fx;
            let dy = (ry + r_tl) - fy;
            if dx > 0.0 && dy > 0.0 {
                (dx * dx + dy * dy).sqrt() - r_tl
            } else {
                dx.max(dy) - r_tl
            }
        } else {
            // Bottom-left quadrant
            let dx = (rx + r_bl) - fx;
            let dy = fy - (ry + rh - r_bl);
            if dx > 0.0 && dy > 0.0 {
                (dx * dx + dy * dy).sqrt() - r_bl
            } else {
                dx.max(dy) - r_bl
            }
        }
    } else if fy < mid_y {
        // Top-right quadrant
        let dx = fx - (rx + rw - r_tr);
        let dy = (ry + r_tr) - fy;
        if dx > 0.0 && dy > 0.0 {
            (dx * dx + dy * dy).sqrt() - r_tr
        } else {
            dx.max(dy) - r_tr
        }
    } else {
        // Bottom-right quadrant
        let dx = fx - (rx + rw - r_br);
        let dy = fy - (ry + rh - r_br);
        if dx > 0.0 && dy > 0.0 {
            (dx * dx + dy * dy).sqrt() - r_br
        } else {
            dx.max(dy) - r_br
        }
    }
}

/// Tests whether the point (fx, fy) lies inside a rounded rectangle.
#[inline]
pub fn is_inside_rounded_rect(fx: f32, fy: f32, rect: &Rect, radii: [f32; 4]) -> bool {
    sdf_rounded_rect(fx, fy, rect, radii) <= 0.0
}

/// Computes the inverse of an affine matrix, or `None` when it is singular.
pub fn invert_matrix(m: [f32; 6]) -> Option<[f32; 6]> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-6 {
        return None;
    }
    let inv_det = 1.0 / det;
    let a = m[3] * inv_det;
    let b = -m[1] * inv_det;
    let c = -m[2] * inv_det;
    let d = m[0] * inv_det;
    let e = -(a * m[4] + c * m[5]);
    let f = -(b * m[4] + d * m[5]);
    Some([a, b, c, d, e, f])
}

/// Maps a point through an affine matrix.
#[inline]
pub fn apply_matrix(m: [f32; 6], x: f32, y: f32) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

/// Approximates the uniform scale factor of a matrix (geometric mean of axes).
pub fn matrix_scale(m: [f32; 6]) -> f32 {
    let det = (m[0] * m[3] - m[1] * m[2]).abs();
    det.sqrt().max(0.0001)
}

/// Tests whether a point (px, py) lies inside the CSS `clip-path` given the bounding rectangle.
pub fn is_point_inside_clip_path(clip_path: &ClipPath, bounds: &Rect, px: f32, py: f32) -> bool {
    match clip_path {
        ClipPath::None => true,
        ClipPath::Circle {
            radius,
            center_x,
            center_y,
        } => {
            let r = match radius {
                Length::Px(p) => *p,
                Length::Percent(pct) => {
                    (bounds.width().hypot(bounds.height()) / std::f32::consts::SQRT_2) * pct / 100.0
                }
                _ => 50.0,
            };
            let cx = bounds.x()
                + match center_x {
                    Length::Px(p) => *p,
                    Length::Percent(pct) => bounds.width() * pct / 100.0,
                    _ => bounds.width() / 2.0,
                };
            let cy = bounds.y()
                + match center_y {
                    Length::Px(p) => *p,
                    Length::Percent(pct) => bounds.height() * pct / 100.0,
                    _ => bounds.height() / 2.0,
                };
            let dx = px - cx;
            let dy = py - cy;
            dx * dx + dy * dy <= r * r
        }
        ClipPath::Ellipse {
            radius_x,
            radius_y,
            center_x,
            center_y,
        } => {
            let rx = match radius_x {
                Length::Px(p) => *p,
                Length::Percent(pct) => bounds.width() * pct / 100.0,
                _ => bounds.width() / 2.0,
            }
            .max(0.1);
            let ry = match radius_y {
                Length::Px(p) => *p,
                Length::Percent(pct) => bounds.height() * pct / 100.0,
                _ => bounds.height() / 2.0,
            }
            .max(0.1);
            let cx = bounds.x()
                + match center_x {
                    Length::Px(p) => *p,
                    Length::Percent(pct) => bounds.width() * pct / 100.0,
                    _ => bounds.width() / 2.0,
                };
            let cy = bounds.y()
                + match center_y {
                    Length::Px(p) => *p,
                    Length::Percent(pct) => bounds.height() * pct / 100.0,
                    _ => bounds.height() / 2.0,
                };
            let dx = (px - cx) / rx;
            let dy = (py - cy) / ry;
            dx * dx + dy * dy <= 1.0
        }
        ClipPath::Inset {
            top,
            right,
            bottom,
            left,
            round,
        } => {
            let t = match top {
                Length::Px(p) => *p,
                Length::Percent(pct) => bounds.height() * pct / 100.0,
                _ => 0.0,
            };
            let r = match right {
                Length::Px(p) => *p,
                Length::Percent(pct) => bounds.width() * pct / 100.0,
                _ => 0.0,
            };
            let b = match bottom {
                Length::Px(p) => *p,
                Length::Percent(pct) => bounds.height() * pct / 100.0,
                _ => 0.0,
            };
            let l = match left {
                Length::Px(p) => *p,
                Length::Percent(pct) => bounds.width() * pct / 100.0,
                _ => 0.0,
            };
            let min_x = bounds.x() + l;
            let max_x = bounds.x() + bounds.width() - r;
            let min_y = bounds.y() + t;
            let max_y = bounds.y() + bounds.height() - b;
            let rw = (max_x - min_x).max(0.0);
            let rh = (max_y - min_y).max(0.0);
            let inset_rect = Rect::new(min_x, min_y, rw, rh);
            if let Some(radii_lens) = round {
                let r0 = match radii_lens[0] {
                    Length::Px(p) => p,
                    Length::Percent(pct) => rw.min(rh) * pct / 100.0,
                    _ => 0.0,
                };
                let r1 = match radii_lens[1] {
                    Length::Px(p) => p,
                    Length::Percent(pct) => rw.min(rh) * pct / 100.0,
                    _ => 0.0,
                };
                let r2 = match radii_lens[2] {
                    Length::Px(p) => p,
                    Length::Percent(pct) => rw.min(rh) * pct / 100.0,
                    _ => 0.0,
                };
                let r3 = match radii_lens[3] {
                    Length::Px(p) => p,
                    Length::Percent(pct) => rw.min(rh) * pct / 100.0,
                    _ => 0.0,
                };
                is_inside_rounded_rect(px, py, &inset_rect, [r0, r1, r2, r3])
            } else {
                px >= min_x && px <= max_x && py >= min_y && py <= max_y
            }
        }
        ClipPath::Polygon(pts) => {
            let n = pts.len();
            if n < 3 {
                return true;
            }
            let resolve_pt = |i: usize| -> (f32, f32) {
                let (x_len, y_len) = &pts[i];
                let x = bounds.x()
                    + match x_len {
                        Length::Px(p) => *p,
                        Length::Percent(pct) => bounds.width() * pct / 100.0,
                        _ => 0.0,
                    };
                let y = bounds.y()
                    + match y_len {
                        Length::Px(p) => *p,
                        Length::Percent(pct) => bounds.height() * pct / 100.0,
                        _ => 0.0,
                    };
                (x, y)
            };

            let mut inside = false;
            for i in 0..n {
                let (x1, y1) = resolve_pt(i);
                let (x2, y2) = resolve_pt((i + 1) % n);
                if ((y1 > py) != (y2 > py)) && (px < (x2 - x1) * (py - y1) / (y2 - y1 + 1e-6) + x1)
                {
                    inside = !inside;
                }
            }
            inside
        }
        ClipPath::Url(_) => true,
    }
}
