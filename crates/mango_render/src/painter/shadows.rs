//! Box shadow and text shadow rasterization.

use mango_core::{Color, Rect};

use crate::font::{FontFamily, FontStyle, FontWeight, font_manager};
use crate::painter::blend::blend_pixel_mode;
use crate::painter::shapes::{fill_rounded_rect_clipped, intersect_rect, sdf_rounded_rect};

/// Performs an in-place separable box blur over an `alpha` mask (`w * h` bytes).
/// Running 3 passes approximates a Gaussian blur with σ ≈ radius at O(w * h) cost.
fn box_blur_alpha_3pass(alpha: &mut [u8], w: usize, h: usize, radius: usize) {
    if w == 0 || h == 0 || radius == 0 || alpha.len() < w.saturating_mul(h) {
        return;
    }
    let mut tmp = vec![0u8; w * h];
    let window = (radius * 2 + 1) as u32;

    for _ in 0..3 {
        // Horizontal pass: alpha -> tmp
        for y in 0..h {
            let row = y * w;
            let mut sum = alpha[row] as u32 * (radius as u32 + 1);
            for dx in 1..=radius {
                let x = dx.min(w - 1);
                sum += alpha[row + x] as u32;
            }
            for x in 0..w {
                tmp[row + x] = ((sum + window / 2) / window).min(255) as u8;
                let add_x = (x + radius + 1).min(w - 1);
                let sub_x = x.saturating_sub(radius);
                sum = sum + alpha[row + add_x] as u32 - alpha[row + sub_x] as u32;
            }
        }
        // Vertical pass: tmp -> alpha
        for x in 0..w {
            let mut sum = tmp[x] as u32 * (radius as u32 + 1);
            for dy in 1..=radius {
                let y = dy.min(h - 1);
                sum += tmp[y * w + x] as u32;
            }
            for y in 0..h {
                alpha[y * w + x] = ((sum + window / 2) / window).min(255) as u8;
                let add_y = (y + radius + 1).min(h - 1);
                let sub_y = y.saturating_sub(radius);
                sum = sum + tmp[add_y * w + x] as u32 - tmp[sub_y * w + x] as u32;
            }
        }
    }
}

/// Paints a blurred or crisp text shadow by rasterizing the text once into an alpha mask
/// and applying a 3-pass separable box blur (Gaussian approximation).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_text_shadow(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    text: &str,
    x: f32,
    y: f32,
    color: Color,
    font_size: f32,
    weight: FontWeight,
    family: FontFamily,
    style: FontStyle,
    blur_radius: f32,
    letter_spacing: f32,
    active_clip: Rect,
) {
    if color.a == 0 || font_size <= 0.5 || text.is_empty() || buf_width == 0 || buf_height == 0 {
        return;
    }
    let fm = font_manager();
    let blur = blur_radius.max(0.0);
    if blur <= 0.5 {
        fm.rasterize_text_clipped(
            buffer,
            buf_width,
            buf_height,
            x.round() as i32,
            y.round() as i32,
            text,
            color,
            font_size,
            weight,
            family,
            style,
            letter_spacing,
            active_clip,
        );
        return;
    }

    let box_radius = (blur * 0.5).round().clamp(1.0, 24.0) as usize;
    let pad = (box_radius as f32 * 3.0).ceil();
    let (tw, th) = fm.measure_text_with_spacing(text, font_size, weight, family, letter_spacing);
    let (ascent, descent, _) = fm.font_metrics(family, weight, font_size);
    let est_h = (ascent + descent).max(th).max(font_size * 1.2);
    let italic_pad = if matches!(style, FontStyle::Italic | FontStyle::Oblique) {
        font_size * 0.35
    } else {
        0.0
    };
    let text_min_x = x - 4.0 - pad;
    let text_min_y = y - 4.0 - pad;
    let text_max_x = x + tw.max(font_size) + italic_pad + 6.0 + pad;
    let text_max_y = y + est_h + 6.0 + pad;

    // Restrict offscreen mask to the visible clip expanded by blur pad.
    let clip_x1 = active_clip.x().max(0.0);
    let clip_y1 = active_clip.y().max(0.0);
    let clip_x2 = (active_clip.x() + active_clip.width()).min(buf_width as f32);
    let clip_y2 = (active_clip.y() + active_clip.height()).min(buf_height as f32);
    if clip_x2 <= clip_x1 || clip_y2 <= clip_y1 {
        return;
    }

    let min_x = text_min_x.max(clip_x1 - pad).floor() as i32;
    let min_y = text_min_y.max(clip_y1 - pad).floor() as i32;
    let max_x = text_max_x.min(clip_x2 + pad).ceil() as i32;
    let max_y = text_max_y.min(clip_y2 + pad).ceil() as i32;
    if max_x <= min_x || max_y <= min_y {
        return;
    }

    let mask_w = (max_x - min_x) as usize;
    let mask_h = (max_y - min_y) as usize;
    const MAX_MASK_PIXELS: usize = 4 * 1024 * 1024;
    if mask_w == 0 || mask_h == 0 || mask_w.saturating_mul(mask_h) > MAX_MASK_PIXELS {
        fm.rasterize_text_clipped(
            buffer,
            buf_width,
            buf_height,
            x.round() as i32,
            y.round() as i32,
            text,
            color,
            font_size,
            weight,
            family,
            style,
            letter_spacing,
            active_clip,
        );
        return;
    }

    let mut mask_buf = vec![0u32; mask_w * mask_h];
    let mask_clip = Rect::new(0.0, 0.0, mask_w as f32, mask_h as f32);
    fm.rasterize_text_rgba_clipped(
        &mut mask_buf,
        mask_w as u32,
        mask_h as u32,
        x.round() as i32 - min_x,
        y.round() as i32 - min_y,
        text,
        Color::rgba(color.r, color.g, color.b, 255),
        font_size,
        weight,
        family,
        style,
        letter_spacing,
        mask_clip,
    );

    let mut alpha: Vec<u8> = mask_buf.into_iter().map(|px| (px >> 24) as u8).collect();
    box_blur_alpha_3pass(&mut alpha, mask_w, mask_h, box_radius);

    let cx1 = clip_x1.floor() as i32;
    let cy1 = clip_y1.floor() as i32;
    let cx2 = clip_x2.ceil() as i32;
    let cy2 = clip_y2.ceil() as i32;
    let base_a = color.a as u32;
    let sr = color.r as u32;
    let sg = color.g as u32;
    let sb = color.b as u32;

    for my in 0..mask_h {
        let py = min_y + my as i32;
        if py < cy1 || py >= cy2 || py < 0 || py >= buf_height as i32 {
            continue;
        }
        let row_dst = (py as u32 * buf_width) as usize;
        let row_src = my * mask_w;
        for mx in 0..mask_w {
            let a = alpha[row_src + mx] as u32;
            if a == 0 {
                continue;
            }
            let px = min_x + mx as i32;
            if px < cx1 || px >= cx2 || px < 0 || px >= buf_width as i32 {
                continue;
            }
            let eff_a = (a * base_a + 127) / 255;
            if eff_a == 0 {
                continue;
            }
            let idx = row_dst + px as usize;
            if idx >= buffer.len() {
                continue;
            }
            if eff_a == 255 {
                buffer[idx] = color.to_rgb_u32();
            } else {
                let inv_a = 255 - eff_a;
                let bg = buffer[idx];
                let bg_r = (bg >> 16) & 0xFF;
                let bg_g = (bg >> 8) & 0xFF;
                let bg_b = bg & 0xFF;
                let r = ((sr * eff_a + bg_r * inv_a + 127) / 255).min(255);
                let g = ((sg * eff_a + bg_g * inv_a + 127) / 255).min(255);
                let b = ((sb * eff_a + bg_b * inv_a + 127) / 255).min(255);
                buffer[idx] = (r << 16) | (g << 8) | b;
            }
        }
    }
}

/// Paints an inset or outset box shadow with rounded corners and multi-step blur.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_box_shadow(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    rect: &Rect,
    color: Color,
    offset_x: f32,
    offset_y: f32,
    blur_radius: f32,
    spread_radius: f32,
    radii: [f32; 4],
    inset: bool,
    active_clip: Rect,
    active_blend: mango_css::values::BlendMode,
) {
    if color.a == 0 {
        return;
    }
    if inset {
        let inset_clip = intersect_rect(active_clip, *rect);
        if inset_clip.width() <= 0.0 || inset_clip.height() <= 0.0 {
            return;
        }
        let blur = blur_radius.max(0.0);
        if blur <= 0.5 {
            let inner_rect = Rect::new(
                rect.x() + offset_x + spread_radius,
                rect.y() + offset_y + spread_radius,
                (rect.width() - spread_radius * 2.0).max(0.0),
                (rect.height() - spread_radius * 2.0).max(0.0),
            );
            let clip_out = Some((&inner_rect, radii));
            fill_rounded_rect_clipped(
                buffer,
                buf_width,
                buf_height,
                rect,
                color,
                radii,
                clip_out,
                inset_clip,
                active_blend,
            );
        } else {
            let inner_rect = Rect::new(
                rect.x() + offset_x + spread_radius,
                rect.y() + offset_y + spread_radius,
                (rect.width() - spread_radius * 2.0).max(0.0),
                (rect.height() - spread_radius * 2.0).max(0.0),
            );
            let sigma = (blur * 0.55).max(0.5);
            let inv_2_sigma_sq = 1.0 / (2.0 * sigma * sigma);
            let base_a = color.a as f32;

            let min_x = (inset_clip.x().max(0.0) as u32).min(buf_width);
            let min_y = (inset_clip.y().max(0.0) as u32).min(buf_height);
            let max_x = ((inset_clip.x() + inset_clip.width()).max(0.0) as u32).min(buf_width);
            let max_y = ((inset_clip.y() + inset_clip.height()).max(0.0) as u32).min(buf_height);

            for y in min_y..max_y {
                let fy = y as f32 + 0.5;
                let row_offset = (y * buf_width) as usize;
                for x in min_x..max_x {
                    let fx = x as f32 + 0.5;
                    let d_elem = sdf_rounded_rect(fx, fy, rect, radii);
                    if d_elem >= 0.5 {
                        continue;
                    }
                    let cov_elem = (0.5 - d_elem).clamp(0.0, 1.0);
                    let d_inner = sdf_rounded_rect(fx, fy, &inner_rect, radii);
                    let shadow_cov = if d_inner >= 0.0 {
                        (d_inner + 0.5).clamp(0.0, 1.0)
                    } else {
                        let dist = -d_inner;
                        (-dist * dist * inv_2_sigma_sq).exp()
                    };
                    let total_cov = cov_elem * shadow_cov;
                    if total_cov <= 0.002 {
                        continue;
                    }
                    let eff_a = (base_a * total_cov).round() as u8;
                    if eff_a > 0 {
                        let blended_color = Color::rgba(color.r, color.g, color.b, eff_a);
                        let idx = row_offset + x as usize;
                        if idx < buffer.len() {
                            buffer[idx] =
                                blend_pixel_mode(blended_color, buffer[idx], active_blend);
                        }
                    }
                }
            }
        }
        return;
    }

    let clip_out = Some((rect, radii));
    let blur = blur_radius.max(0.0);
    if blur <= 0.5 {
        let shadow_rect = Rect::new(
            rect.x() + offset_x - spread_radius,
            rect.y() + offset_y - spread_radius,
            (rect.width() + spread_radius * 2.0).max(0.0),
            (rect.height() + spread_radius * 2.0).max(0.0),
        );
        let r = intersect_rect(active_clip, shadow_rect);
        if r.width() > 0.0 && r.height() > 0.0 {
            fill_rounded_rect_clipped(
                buffer,
                buf_width,
                buf_height,
                &shadow_rect,
                color,
                radii,
                clip_out,
                active_clip,
                active_blend,
            );
        }
    } else {
        let extent = spread_radius + blur * 2.5;
        let min_x = ((rect.x() + offset_x - extent).min(rect.x()) as i32)
            .max(active_clip.x() as i32)
            .max(0) as u32;
        let min_y = ((rect.y() + offset_y - extent).min(rect.y()) as i32)
            .max(active_clip.y() as i32)
            .max(0) as u32;
        let max_x = (((rect.right() + offset_x + extent).max(rect.right()).ceil()) as i32)
            .min((active_clip.x() + active_clip.width()) as i32)
            .min(buf_width as i32)
            .max(0) as u32;
        let max_y = (((rect.bottom() + offset_y + extent)
            .max(rect.bottom())
            .ceil()) as i32)
            .min((active_clip.y() + active_clip.height()) as i32)
            .min(buf_height as i32)
            .max(0) as u32;

        let shadow_base = Rect::new(
            rect.x() + offset_x - spread_radius,
            rect.y() + offset_y - spread_radius,
            (rect.width() + spread_radius * 2.0).max(0.0),
            (rect.height() + spread_radius * 2.0).max(0.0),
        );
        let shadow_radii = [
            (radii[0] + spread_radius).max(0.0),
            (radii[1] + spread_radius).max(0.0),
            (radii[2] + spread_radius).max(0.0),
            (radii[3] + spread_radius).max(0.0),
        ];
        let sigma = (blur * 0.55).max(0.5);
        let inv_2_sigma_sq = 1.0 / (2.0 * sigma * sigma);
        let base_a = color.a as f32;

        for y in min_y..max_y {
            let fy = y as f32 + 0.5;
            let row_offset = (y * buf_width) as usize;
            for x in min_x..max_x {
                let fx = x as f32 + 0.5;
                let d_in = sdf_rounded_rect(fx, fy, rect, radii);
                if d_in <= -0.5 {
                    continue;
                }
                let cov_out = (d_in + 0.5).clamp(0.0, 1.0);
                let d_shadow = sdf_rounded_rect(fx, fy, &shadow_base, shadow_radii);
                let shadow_cov = if d_shadow <= 0.0 {
                    (0.5 - d_shadow).clamp(0.0, 1.0)
                } else {
                    (-d_shadow * d_shadow * inv_2_sigma_sq).exp()
                };
                let total_cov = cov_out * shadow_cov;
                if total_cov <= 0.002 {
                    continue;
                }
                let eff_a = (base_a * total_cov).round() as u8;
                if eff_a > 0 {
                    let blended_color = Color::rgba(color.r, color.g, color.b, eff_a);
                    let idx = row_offset + x as usize;
                    if idx < buffer.len() {
                        buffer[idx] = blend_pixel_mode(blended_color, buffer[idx], active_blend);
                    }
                }
            }
        }
    }
}
