//! Vector shape rasterization: rounded rectangles, SDF coverage, lines, gradients.

use mango_core::Color;

use crate::painter::affine::{apply_matrix, invert_matrix, transformed_bounds};
use crate::painter::blend::{blend_pixel, blend_pixel_mode, fill_rect_mode};

/// Intersects two rectangles, returning a rectangle with zero width/height if they do not overlap.
#[inline]
pub(crate) fn intersect_rect(a: mango_core::Rect, b: mango_core::Rect) -> mango_core::Rect {
    let x1 = a.x().max(b.x());
    let y1 = a.y().max(b.y());
    let x2 = (a.x() + a.width()).min(b.x() + b.width());
    let y2 = (a.y() + a.height()).min(b.y() + b.height());
    let w = (x2 - x1).max(0.0);
    let h = (y2 - y1).max(0.0);
    mango_core::Rect::new(x1, y1, w, h)
}

/// Normalizes corner radii per CSS Backgrounds 3 §5.2: when the sum of any
/// two adjacent radii exceeds the corresponding side length, all four radii
/// are scaled proportionally by `min(1, available / sum)` so the shape stays valid.
pub(crate) fn normalize_radii(w: f32, h: f32, radii: [f32; 4]) -> [f32; 4] {
    let r = [
        radii[0].max(0.0),
        radii[1].max(0.0),
        radii[2].max(0.0),
        radii[3].max(0.0),
    ];
    if w <= 0.0 || h <= 0.0 {
        return [0.0; 4];
    }
    let mut scale: f32 = 1.0;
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
pub(crate) fn sdf_rounded_rect(fx: f32, fy: f32, rect: &mango_core::Rect, radii: [f32; 4]) -> f32 {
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

pub fn is_inside_rounded_rect(fx: f32, fy: f32, rect: &mango_core::Rect, radii: [f32; 4]) -> bool {
    sdf_rounded_rect(fx, fy, rect, radii) <= 0.0
}

/// Fill a rounded rectangle in the pixel buffer, optionally clipping out an inner region.
/// Uses analytical SDF subpixel coverage anti-aliasing so thin 1px/2px borders and curves
/// render continuous, unbroken lines.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_rounded_rect_clipped(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    rect: &mango_core::Rect,
    color: Color,
    radii: [f32; 4], // [top-left, top-right, bottom-right, bottom-left]
    clip_out: Option<(&mango_core::Rect, [f32; 4])>,
    clip: mango_core::Rect,
    blend_mode: mango_css::values::BlendMode,
) {
    if color.a == 0 {
        return;
    }
    let rx = rect.x();
    let ry = rect.y();
    let rw = rect.width();
    let rh = rect.height();

    if rw <= 0.0 || rh <= 0.0 {
        return;
    }

    let solid_pixel = color.to_rgb_u32();
    let needs_blend = color.a < 255 || blend_mode != mango_css::values::BlendMode::Normal;

    let cx1 = clip.x().max(0.0) as i32;
    let cy1 = clip.y().max(0.0) as i32;
    let cx2 = ((clip.x() + clip.width()) as i32).min(buf_width as i32);
    let cy2 = ((clip.y() + clip.height()) as i32).min(buf_height as i32);

    let x_start = ((rx - 1.0) as i32).max(cx1).max(0) as u32;
    let y_start = ((ry - 1.0) as i32).max(cy1).max(0) as u32;
    let x_end = ((((rx + rw + 1.0).ceil()) as i32).min(cx2).max(0) as u32).min(buf_width);
    let y_end = ((((ry + rh + 1.0).ceil()) as i32).min(cy2).max(0) as u32).min(buf_height);

    let has_clip_out = clip_out.is_some();
    let (clip_rect, clip_radii) = clip_out.unwrap_or((rect, [0.0; 4]));
    let n = normalize_radii(rw, rh, radii);
    let clip_n = normalize_radii(clip_rect.width(), clip_rect.height(), clip_radii);

    // Per-pixel subpixel coverage from the exact distance field. This is the
    // reference path, used for rows that cross a corner arc and for the single
    // scanlines that straddle a horizontal edge.
    let paint_pixels = |buffer: &mut [u32], row_offset: usize, from: u32, to: u32, fy: f32| {
        for px in from..to {
            let fx = px as f32 + 0.5;
            let cov_out = (0.5 - sdf_rounded_rect(fx, fy, rect, radii)).clamp(0.0, 1.0);
            if cov_out <= 0.0 {
                continue;
            }
            let cov = if has_clip_out {
                let cov_in = (0.5 - sdf_rounded_rect(fx, fy, clip_rect, clip_radii)).clamp(0.0, 1.0);
                cov_out * (1.0 - cov_in)
            } else {
                cov_out
            };
            if cov <= 0.001 {
                continue;
            }
            let idx = row_offset + px as usize;
            if idx >= buffer.len() {
                continue;
            }
            if cov >= 0.999 && !needs_blend {
                buffer[idx] = solid_pixel;
            } else {
                let eff_a = ((color.a as f32) * cov).round() as u8;
                if eff_a > 0 {
                    let blended_color = Color::rgba(color.r, color.g, color.b, eff_a);
                    buffer[idx] = blend_pixel_mode(blended_color, buffer[idx], blend_mode);
                }
            }
        }
    };

    // Vertical extent, in scanline centers, where no corner arc can influence a
    // pixel's coverage. Inside it coverage depends only on the horizontal
    // distance to a vertical edge, so whole runs of pixels are fully covered and
    // can be filled in bulk. Everything else keeps the exact per-pixel path.
    let outer_flat_top = ry + n[0].max(n[1]);
    let outer_flat_bottom = ry + rh - n[2].max(n[3]);
    let inner_flat_top = clip_rect.y() + clip_n[0].max(clip_n[1]);
    let inner_flat_bottom = clip_rect.y() + clip_rect.height() - clip_n[2].max(clip_n[3]);

    // Fully covered pixel columns between two vertical edges (inclusive).
    let solid_columns = |left: f32, right: f32, from: i64, to: i64| -> Option<(i64, i64)> {
        let first = (left.ceil() as i64).max(from);
        let last = ((right - 1.0).floor() as i64).min(to);
        (first <= last).then_some((first, last))
    };

    for py in y_start..y_end {
        let fy = py as f32 + 0.5;
        let row_offset = (py * buf_width) as usize;

        let flat_outer = fy >= outer_flat_top + 0.5 && fy <= outer_flat_bottom - 0.5;
        let flat_inner =
            fy >= inner_flat_top + 0.5 && fy <= inner_flat_bottom - 0.5;
        if !flat_outer || (has_clip_out && !flat_inner) {
            paint_pixels(buffer, row_offset, x_start, x_end, fy);
            continue;
        }

        let from = x_start as i64;
        let to = x_end as i64 - 1;

        // Columns whose centers are at least half a pixel inside a vertical edge
        // are fully covered; see `solid_columns`.
        let Some((outer_first, outer_last)) = solid_columns(rx, rx + rw, from, to) else {
            paint_pixels(buffer, row_offset, x_start, x_end, fy);
            continue;
        };

        let fill_run = |buffer: &mut [u32], first: i64, last: i64| {
            if last < first {
                return;
            }
            let start = row_offset + first as usize;
            let end = row_offset + (last as usize + 1);
            if end > buffer.len() {
                return;
            }
            let run = &mut buffer[start..end];
            if !needs_blend {
                run.fill(solid_pixel);
            } else {
                for pixel in run.iter_mut() {
                    *pixel = blend_pixel_mode(color, *pixel, blend_mode);
                }
            }
        };

        // Exact per-pixel pass over the anti-aliased columns. Ranges never
        // overlap a filled run, so a pixel is never blended twice.
        let paint_edge_columns = |buffer: &mut [u32], a: i64, b: i64| {
            let a = (a.max(from) as u32).min(x_end);
            let b = (b.min(to + 1) as u32).min(x_end);
            if a < b {
                paint_pixels(buffer, row_offset, a, b, fy);
            }
        };

        // Anti-aliased columns: just outside each vertical edge and on both
        // sides of the hole.
        let mut edges: [(i64, i64); 4] = [
            (outer_first - 2, outer_first - 1),
            (i64::MAX, i64::MAX),
            (i64::MIN, i64::MIN),
            (outer_last + 1, outer_last + 2),
        ];
        if has_clip_out {
            let hole_left = (clip_rect.x() - 1.0).floor() as i64;
            let hole_right = (clip_rect.x() + clip_rect.width()).ceil() as i64;
            // Ring: the hole spans `hole_left..=`..`hole_right`; those columns
            // are empty and are skipped entirely.
            fill_run(buffer, outer_first, hole_left.min(outer_last));
            fill_run(buffer, hole_right.max(outer_first), outer_last);
            edges[1] = (hole_left + 1, (hole_left + 2).min(hole_right - 1));
            edges[2] = ((hole_right - 2).max(hole_left + 1), hole_right - 1);
        } else {
            fill_run(buffer, outer_first, outer_last);
        }

        // Merge adjacent/overlapping ranges so each column is painted once.
        let mut merged: [(i64, i64); 4] = [(0, -1); 4];
        let mut count = 0usize;
        for (mut a, mut b) in edges {
            if a > b {
                continue;
            }
            a = a.max(from);
            b = b.min(to);
            if a > b {
                continue;
            }
            let mut placed = false;
            for slot in merged[..count].iter_mut() {
                if a <= slot.1 + 1 && b + 1 >= slot.0 {
                    slot.0 = slot.0.min(a);
                    slot.1 = slot.1.max(b);
                    placed = true;
                    break;
                }
            }
            if !placed {
                merged[count] = (a, b);
                count += 1;
            }
        }
        for (a, b) in merged.into_iter().take(count) {
            paint_edge_columns(buffer, a, b + 1);
        }
    }
}

/// Fill a rounded rectangle in the pixel buffer.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_rounded_rect(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    rect: &mango_core::Rect,
    color: Color,
    radii: [f32; 4], // [top-left, top-right, bottom-right, bottom-left]
    clip: mango_core::Rect,
    blend_mode: mango_css::values::BlendMode,
) {
    let x0 = rect.x().round();
    let y0 = rect.y().round();
    let x1 = (rect.x() + rect.width()).round();
    let y1 = (rect.y() + rect.height()).round();
    let w = (x1 - x0).max(0.0);
    let h = (y1 - y0).max(0.0);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let snapped = mango_core::Rect::new(x0, y0, w, h);

    if radii[0] == 0.0 && radii[1] == 0.0 && radii[2] == 0.0 && radii[3] == 0.0 {
        let r = intersect_rect(clip, snapped);
        if r.width() > 0.0 && r.height() > 0.0 {
            let rx0 = r.x().round() as i32;
            let ry0 = r.y().round() as i32;
            let rx1 = (r.x() + r.width()).round() as i32;
            let ry1 = (r.y() + r.height()).round() as i32;
            let rw = (rx1 - rx0).max(0) as u32;
            let rh = (ry1 - ry0).max(0) as u32;
            if rw > 0 && rh > 0 {
                fill_rect_mode(
                    buffer, buf_width, buf_height, rx0, ry0, rw, rh, color, blend_mode,
                );
            }
        }
        return;
    }
    fill_rounded_rect_clipped(
        buffer, buf_width, buf_height, &snapped, color, radii, None, clip, blend_mode,
    );
}

/// Rasterizes a thick line segment between two points with round-cap distance-field
/// coverage and the active blend mode.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_line_segment(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: Color,
    thickness: f32,
    clip: mango_core::Rect,
    blend_mode: mango_css::values::BlendMode,
) {
    if color.a == 0 || thickness <= 0.0 || buf_width == 0 || buf_height == 0 {
        return;
    }
    let half = thickness * 0.5;
    let min_x = (x1.min(x2) - half - 1.0).max(clip.x()).max(0.0).floor() as i32;
    let min_y = (y1.min(y2) - half - 1.0).max(clip.y()).max(0.0).floor() as i32;
    let max_x = ((x1.max(x2) + half + 1.0)
        .min(clip.right())
        .min(buf_width as f32)
        .ceil() as i32)
        .clamp(0, buf_width as i32);
    let max_y = ((y1.max(y2) + half + 1.0)
        .min(clip.bottom())
        .min(buf_height as f32)
        .ceil() as i32)
        .clamp(0, buf_height as i32);
    if min_x >= max_x || min_y >= max_y {
        return;
    }
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len2 = dx * dx + dy * dy;
    let is_dot = len2 < 1e-8;
    for py in (min_y as u32)..(max_y as u32) {
        let fy = py as f32 + 0.5;
        let row = (py * buf_width) as usize;
        for px in (min_x as u32)..(max_x as u32) {
            let fx = px as f32 + 0.5;
            let dist = if is_dot {
                ((fx - x1) * (fx - x1) + (fy - y1) * (fy - y1)).sqrt()
            } else {
                let t = (((fx - x1) * dx + (fy - y1) * dy) / len2).clamp(0.0, 1.0);
                let cx = x1 + dx * t;
                let cy = y1 + dy * t;
                ((fx - cx) * (fx - cx) + (fy - cy) * (fy - cy)).sqrt()
            };
            let cov = (half + 0.5 - dist).clamp(0.0, 1.0);
            if cov <= 0.001 {
                continue;
            }
            let idx = row + px as usize;
            if idx >= buffer.len() {
                continue;
            }
            if cov >= 0.999 && color.a == 255 && blend_mode == mango_css::values::BlendMode::Normal
            {
                buffer[idx] = color.to_rgb_u32();
            } else {
                let eff_a = ((color.a as f32) * cov).round().clamp(0.0, 255.0) as u8;
                if eff_a == 0 {
                    continue;
                }
                let c = Color::rgba(color.r, color.g, color.b, eff_a);
                buffer[idx] = blend_pixel_mode(c, buffer[idx], blend_mode);
            }
        }
    }
}

/// Rasterizes a CSS gradient into the given rectangle, honoring rounded corners
/// and the active transform.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_gradient(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    rect: &mango_core::Rect,
    gradient: &mango_css::values::Gradient,
    radii: [f32; 4],
    opacity: f32,
    clip: mango_core::Rect,
    transform: [f32; 6],
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 || opacity <= 0.0 {
        return;
    }
    let Some(inv) = invert_matrix(transform) else {
        return;
    };
    let bounds = intersect_rect(clip, transformed_bounds(rect, transform));
    if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return;
    }

    let grad_w = rect.width().max(1.0) as u32;
    let grad_h = rect.height().max(1.0) as u32;
    let pixels = gradient.rasterize(grad_w, grad_h);
    if pixels.is_empty() {
        return;
    }
    let has_radii = radii.iter().any(|r| *r > 0.0);
    let alpha_scale = opacity.clamp(0.0, 1.0);

    let x_start = bounds.x().round().max(0.0) as u32;
    let y_start = bounds.y().round().max(0.0) as u32;
    let x_end = ((bounds.x() + bounds.width()).round() as u32).min(buf_width);
    let y_end = ((bounds.y() + bounds.height()).round() as u32).min(buf_height);

    for py in y_start..y_end {
        let row = (py * buf_width) as usize;
        for px in x_start..x_end {
            let fx = px as f32 + 0.5;
            let fy = py as f32 + 0.5;
            let (sx, sy) = apply_matrix(inv, fx, fy);
            if sx < rect.x() || sx >= rect.x() + rect.width() {
                continue;
            }
            if sy < rect.y() || sy >= rect.y() + rect.height() {
                continue;
            }
            if has_radii && !is_inside_rounded_rect(sx, sy, rect, radii) {
                continue;
            }
            let gx = ((sx - rect.x()) / rect.width() * grad_w as f32) as u32;
            let gy = ((sy - rect.y()) / rect.height() * grad_h as f32) as u32;
            let gx = gx.min(grad_w.saturating_sub(1));
            let gy = gy.min(grad_h.saturating_sub(1));
            let src = pixels[(gy * grad_w + gx) as usize];
            let mut color = Color::rgba(
                ((src >> 16) & 0xFF) as u8,
                ((src >> 8) & 0xFF) as u8,
                (src & 0xFF) as u8,
                ((src >> 24) & 0xFF) as u8,
            );
            if alpha_scale < 1.0 {
                color.a = ((color.a as f32) * alpha_scale).round() as u8;
            }
            if color.a == 0 {
                continue;
            }
            let idx = row + px as usize;
            if idx < buffer.len() {
                buffer[idx] = blend_pixel(color, buffer[idx]);
            }
        }
    }
}

#[inline(always)]
fn lerp_pixel_coverage(orig_px: u32, cur_px: u32, cov: f32) -> u32 {
    let o_a = (orig_px >> 24) & 0xff;
    let o_r = (orig_px >> 16) & 0xff;
    let o_g = (orig_px >> 8) & 0xff;
    let o_b = orig_px & 0xff;

    let c_a = (cur_px >> 24) & 0xff;
    let c_r = (cur_px >> 16) & 0xff;
    let c_g = (cur_px >> 8) & 0xff;
    let c_b = cur_px & 0xff;

    let a = (c_a as f32 * cov + o_a as f32 * (1.0 - cov)).round() as u32;
    let r = (c_r as f32 * cov + o_r as f32 * (1.0 - cov)).round() as u32;
    let g = (c_g as f32 * cov + o_g as f32 * (1.0 - cov)).round() as u32;
    let b = (c_b as f32 * cov + o_b as f32 * (1.0 - cov)).round() as u32;

    (a << 24) | (r << 16) | (g << 8) | b
}

/// A compact snapshot of a single corner region's pixels before rounded clipping.
#[derive(Clone, Debug)]
pub(crate) struct CornerSnapshot {
    pub min_x: u32,
    pub min_y: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: smallvec::SmallVec<[u32; 128]>,
}

/// High-efficiency snapshot of only the 4 corner bounding boxes of a rounded rectangle.
/// Avoids snapshotting the entire inner rect, reducing memory and pixel copying by >99%.
#[derive(Clone, Debug)]
pub(crate) struct RoundedClipSnapshot {
    pub rect: mango_core::Rect,
    pub radii: [f32; 4],
    pub corners: [Option<CornerSnapshot>; 4],
}

/// Snapshots only the 4 corner regions affected by rounded clipping.
pub(crate) fn snapshot_corners(
    buffer: &[u32],
    buf_width: u32,
    buf_height: u32,
    rect: &mango_core::Rect,
    radii: [f32; 4],
) -> RoundedClipSnapshot {
    let mut corners: [Option<CornerSnapshot>; 4] = [None, None, None, None];
    let rw = rect.width();
    let rh = rect.height();
    if rw <= 0.0 || rh <= 0.0 {
        return RoundedClipSnapshot {
            rect: *rect,
            radii,
            corners,
        };
    }

    let n = normalize_radii(rw, rh, radii);
    let rx = rect.x();
    let ry = rect.y();

    // 0: TL, 1: TR, 2: BR, 3: BL
    let corner_boxes = [
        (rx, ry, n[0], n[0]),
        (rx + rw - n[1], ry, n[1], n[1]),
        (rx + rw - n[2], ry + rh - n[2], n[2], n[2]),
        (rx, ry + rh - n[3], n[3], n[3]),
    ];

    for (i, &(cx, cy, cw, ch)) in corner_boxes.iter().enumerate() {
        if cw <= 0.0 || ch <= 0.0 {
            continue;
        }
        let min_x = (cx.floor().max(0.0) as u32).min(buf_width);
        let max_x = ((cx + cw).ceil().max(0.0) as u32).min(buf_width);
        let min_y = (cy.floor().max(0.0) as u32).min(buf_height);
        let max_y = ((cy + ch).ceil().max(0.0) as u32).min(buf_height);
        let w = max_x.saturating_sub(min_x);
        let h = max_y.saturating_sub(min_y);
        if w == 0 || h == 0 {
            continue;
        }

        let num_pixels = (w * h) as usize;
        let mut pixels = smallvec::SmallVec::with_capacity(num_pixels);
        for y in min_y..max_y {
            let row_offset = (y * buf_width) as usize;
            for x in min_x..max_x {
                pixels.push(buffer[row_offset + x as usize]);
            }
        }
        corners[i] = Some(CornerSnapshot {
            min_x,
            min_y,
            width: w,
            height: h,
            pixels,
        });
    }

    RoundedClipSnapshot {
        rect: *rect,
        radii,
        corners,
    }
}

/// Restores overwritten pixels outside the rounded corner arcs using pre-captured corner snapshots.
pub(crate) fn restore_outside_rounded_corners(
    buffer: &mut [u32],
    buf_width: u32,
    _buf_height: u32,
    snapshot: &RoundedClipSnapshot,
    clip: mango_core::Rect,
) {
    let clip_min_x = clip.x().max(0.0) as u32;
    let clip_max_x = clip.right().max(0.0) as u32;
    let clip_min_y = clip.y().max(0.0) as u32;
    let clip_max_y = clip.bottom().max(0.0) as u32;

    for corner_opt in &snapshot.corners {
        let Some(corner) = corner_opt else { continue };
        let min_x = corner.min_x.max(clip_min_x);
        let max_x = (corner.min_x + corner.width).min(clip_max_x);
        let min_y = corner.min_y.max(clip_min_y);
        let max_y = (corner.min_y + corner.height).min(clip_max_y);
        if min_x >= max_x || min_y >= max_y {
            continue;
        }

        for y in min_y..max_y {
            let fy = y as f32 + 0.5;
            let row_offset = (y * buf_width) as usize;
            let snap_row = (y - corner.min_y) * corner.width;
            for x in min_x..max_x {
                let snap_idx = (snap_row + (x - corner.min_x)) as usize;
                if snap_idx < corner.pixels.len() {
                    let fx = x as f32 + 0.5;
                    let d = sdf_rounded_rect(fx, fy, &snapshot.rect, snapshot.radii);
                    let buf_idx = row_offset + x as usize;
                    if d >= 0.5 {
                        buffer[buf_idx] = corner.pixels[snap_idx];
                    } else if d > -0.5 {
                        let cov = (0.5 - d).clamp(0.0, 1.0);
                        buffer[buf_idx] =
                            lerp_pixel_coverage(corner.pixels[snap_idx], buffer[buf_idx], cov);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod rounded_span_tests {
    use super::*;

    /// Reference coverage: evaluate the distance field per pixel, no shortcuts.
    fn reference(
        w: u32,
        h: u32,
        rect: &mango_core::Rect,
        radii: [f32; 4],
        ring: Option<(&mango_core::Rect, [f32; 4])>,
        color: Color,
    ) -> Vec<u32> {
        let mut buf = vec![0xFF112233u32; (w * h) as usize];
        for (i, px) in buf.iter_mut().enumerate() {
            *px = 0xFF00_0000 | ((i as u32).wrapping_mul(2654435761) & 0x00FF_FFFF);
        }
        let (clip_rect, clip_radii) = ring.unwrap_or((rect, [0.0; 4]));
        for py in 0..h {
            for px in 0..w {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let cov_out = (0.5 - sdf_rounded_rect(fx, fy, rect, radii)).clamp(0.0, 1.0);
                let cov = if ring.is_some() {
                    let cov_in =
                        (0.5 - sdf_rounded_rect(fx, fy, clip_rect, clip_radii)).clamp(0.0, 1.0);
                    cov_out * (1.0 - cov_in)
                } else {
                    cov_out
                };
                if cov <= 0.001 {
                    continue;
                }
                let idx = (py * w + px) as usize;
                if cov >= 0.999 && color.a == 255 {
                    buf[idx] = color.to_rgb_u32();
                } else {
                    let eff_a = ((color.a as f32) * cov).round() as u8;
                    if eff_a > 0 {
                        let blended = Color::rgba(color.r, color.g, color.b, eff_a);
                        buf[idx] = blend_pixel_mode(
                            blended,
                            buf[idx],
                            mango_css::values::BlendMode::Normal,
                        );
                    }
                }
            }
        }
        buf
    }

    fn paint(
        w: u32,
        h: u32,
        rect: &mango_core::Rect,
        radii: [f32; 4],
        ring: Option<(&mango_core::Rect, [f32; 4])>,
        color: Color,
    ) -> Vec<u32> {
        let mut buf = vec![0xFF112233u32; (w * h) as usize];
        for (i, px) in buf.iter_mut().enumerate() {
            *px = 0xFF00_0000 | ((i as u32).wrapping_mul(2654435761) & 0x00FF_FFFF);
        }
        let full = mango_core::Rect::new(0.0, 0.0, w as f32, h as f32);
        fill_rounded_rect_clipped(
            &mut buf,
            w,
            h,
            rect,
            color,
            radii,
            ring,
            full,
            mango_css::values::BlendMode::Normal,
        );
        buf
    }

    /// The span fast path must be pixel-identical to per-pixel distance-field
    /// coverage for rounded fills and for border rings on every kind of row.
    #[test]
    fn span_path_matches_reference_coverage() {
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut rnd = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) as f32) / ((1u64 << 31) as f32)
        };
        let color = Color::rgba(250, 200, 30, 200);
        for case in 0..200 {
            let w = 6 + (rnd() * 80.0) as u32;
            let h = 6 + (rnd() * 80.0) as u32;
            let x = rnd() * 4.0;
            let y = rnd() * 4.0;
            let rect = mango_core::Rect::new(x, y, (w as f32 - x).max(1.0), (h as f32 - y).max(1.0));
            let radii = [rnd() * 20.0, rnd() * 20.0, rnd() * 20.0, rnd() * 20.0];
            let inner = (case % 2 == 0).then(|| {
                let inset = 0.5 + rnd() * 8.0;
                (
                    mango_core::Rect::new(
                        rect.x() + inset,
                        rect.y() + inset,
                        (rect.width() - 2.0 * inset).max(0.5),
                        (rect.height() - 2.0 * inset).max(0.5),
                    ),
                    [rnd() * 8.0, rnd() * 8.0, rnd() * 8.0, rnd() * 8.0],
                )
            });
            let expected = reference(
                w,
                h,
                &rect,
                radii,
                inner.as_ref().map(|(r, rr)| (r, *rr)),
                color,
            );
            let actual = paint(
                w,
                h,
                &rect,
                radii,
                inner.as_ref().map(|(r, rr)| (r, *rr)),
                color,
            );
            for (i, (a, b)) in actual.iter().zip(expected.iter()).enumerate() {
                assert_eq!(a, b, "case {case} pixel {i} rect {rect:?} radii {radii:?}");
            }
        }
    }
}
