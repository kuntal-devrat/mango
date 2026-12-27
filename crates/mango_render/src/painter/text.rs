//! Text and decorated text rasterization.

use mango_core::{Color, Rect};

use crate::font::{FontFamily, FontStyle, FontWeight, TextDecoration, font_manager};
use crate::painter::affine::{
    apply_matrix, blit_image_transformed, fill_rect_transformed, is_identity, is_pure_translation,
    matrix_scale,
};
use crate::painter::blend::fill_rect_mode;
use crate::painter::shapes::intersect_rect;

/// Computes the decoration rectangle in layout coordinates for a text run.
pub(crate) fn compute_decoration_rect(
    decoration: TextDecoration,
    x: f32,
    y: f32,
    text_w: f32,
    font_size: f32,
    ascent: f32,
) -> Rect {
    let thickness = (font_size / 14.0).max(1.0).round();
    match decoration {
        TextDecoration::Underline => Rect::new(x, y + ascent + 2.0, text_w.ceil(), thickness),
        TextDecoration::LineThrough => {
            Rect::new(x, y + ascent - (font_size * 0.3), text_w.ceil(), thickness)
        }
        TextDecoration::Overline => Rect::new(x, y + 1.0, text_w.ceil(), thickness),
        TextDecoration::None => Rect::new(0.0, 0.0, 0.0, 0.0),
    }
}

/// Rasterizes a text run into the buffer, handling affine transforms, decorations, and blend modes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_text(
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
    decoration: TextDecoration,
    letter_spacing: f32,
    active_clip: Rect,
    transform: [f32; 6],
    active_blend: mango_css::values::BlendMode,
) {
    if color.a == 0 || font_size <= 0.5 || text.is_empty() {
        return;
    }
    let fm = font_manager();

    // Column lengths give the true per-axis scale (handles
    // non-uniform scale + rotation/shear without sqrt(det) distortion).
    let sx = (transform[0] * transform[0] + transform[1] * transform[1]).sqrt();
    let sy = (transform[2] * transform[2] + transform[3] * transform[3]).sqrt();
    let max_s = sx.max(sy).max(1.0);
    let non_uniform = (sx - sy).abs() > 1e-4 * max_s;
    let is_rotated = transform[1].abs() > 1e-4 || transform[2].abs() > 1e-4 || non_uniform;

    if is_rotated {
        let (text_w, text_h) =
            fm.measure_text_with_spacing(text, font_size, weight, family, letter_spacing);
        let w_u32 = text_w.ceil().max(1.0) as u32;
        let h_u32 = text_h.ceil().max(1.0) as u32;
        let mut text_buf = vec![0u32; (w_u32 * h_u32) as usize];
        let local_clip = Rect::new(0.0, 0.0, text_w, text_h);
        fm.rasterize_text_rgba_clipped(
            &mut text_buf,
            w_u32,
            h_u32,
            0,
            0,
            text,
            color,
            font_size,
            weight,
            family,
            style,
            letter_spacing,
            local_clip,
        );
        blit_image_transformed(
            buffer,
            buf_width,
            buf_height,
            x,
            y,
            text_w,
            text_h,
            &text_buf,
            active_clip,
            transform,
            active_blend,
        );
    } else {
        let (draw_x, draw_y, draw_size) = if is_identity(transform) {
            (x.round(), y.round(), font_size)
        } else {
            let (tx, ty) = apply_matrix(transform, x, y);
            let scale = matrix_scale(transform);
            (tx.round(), ty.round(), font_size * scale)
        };
        if draw_size <= 0.5 {
            return;
        }
        fm.rasterize_text_clipped(
            buffer,
            buf_width,
            buf_height,
            draw_x as i32,
            draw_y as i32,
            text,
            color,
            draw_size,
            weight,
            family,
            style,
            letter_spacing * (draw_size / font_size.max(0.001)),
            active_clip,
        );
    }

    if decoration != TextDecoration::None {
        let (text_w, _) =
            fm.measure_text_with_spacing(text, font_size, weight, family, letter_spacing);
        let font = fm.select_font(family, weight);
        let ascent = font
            .horizontal_line_metrics(font_size.max(1.0))
            .map(|lm| lm.ascent)
            .unwrap_or(font_size * 0.8);
        let line_rect = compute_decoration_rect(decoration, x, y, text_w, font_size, ascent);

        if is_identity(transform) {
            let snapped = Rect::new(
                line_rect.x().round(),
                line_rect.y().round(),
                line_rect.width(),
                line_rect.height(),
            );
            let r = intersect_rect(active_clip, snapped);
            if r.width() > 0.0 && r.height() > 0.0 {
                fill_rect_mode(
                    buffer,
                    buf_width,
                    buf_height,
                    r.x() as i32,
                    r.y() as i32,
                    r.width() as u32,
                    r.height() as u32,
                    color,
                    active_blend,
                );
            }
        } else if let Some((tx, ty)) = is_pure_translation(transform) {
            let translated = Rect::new(
                (line_rect.x() + tx).round(),
                (line_rect.y() + ty).round(),
                line_rect.width(),
                line_rect.height(),
            );
            let r = intersect_rect(active_clip, translated);
            if r.width() > 0.0 && r.height() > 0.0 {
                fill_rect_mode(
                    buffer,
                    buf_width,
                    buf_height,
                    r.x() as i32,
                    r.y() as i32,
                    r.width() as u32,
                    r.height() as u32,
                    color,
                    active_blend,
                );
            }
        } else {
            fill_rect_transformed(
                buffer,
                buf_width,
                buf_height,
                &line_rect,
                color,
                None,
                active_clip,
                transform,
                active_blend,
            );
        }
    }
}

/// Rasterizes text filled with a gradient shader.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_text_with_gradient(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    text: &str,
    x: f32,
    y: f32,
    gradient: &mango_css::values::Gradient,
    gradient_rect: Rect,
    font_size: f32,
    weight: FontWeight,
    family: FontFamily,
    style: FontStyle,
    letter_spacing: f32,
    active_clip: Rect,
) {
    let fm = font_manager();
    fm.rasterize_text_gradient_clipped(
        buffer,
        buf_width,
        buf_height,
        x.round() as i32,
        y.round() as i32,
        text,
        gradient,
        gradient_rect,
        font_size,
        weight,
        family,
        style,
        letter_spacing,
        active_clip,
    );
}

/// Evaluates layered/blended background commands into an ARGB buffer and masks through text glyphs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_text_clipped(
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    text: &str,
    x: f32,
    y: f32,
    bg_rect: Rect,
    bg_commands: &[mango_paint::DisplayCommand],
    fg_color: Color,
    font_size: f32,
    weight: FontWeight,
    family: FontFamily,
    style: FontStyle,
    letter_spacing: f32,
    active_clip: Rect,
) {
    use mango_css::values::BlendMode;
    use mango_paint::DisplayCommand;

    let bw = bg_rect.width().ceil().max(1.0) as u32;
    let bh = bg_rect.height().ceil().max(1.0) as u32;
    let total = (bw as usize).saturating_mul(bh as usize);
    if total == 0 || total > 16_777_216 {
        return;
    }

    let mut rgb_buf = vec![0u32; total];
    let mut alpha_buf = vec![0u8; total];
    let ox = bg_rect.x();
    let oy = bg_rect.y();
    let mut blend_stack = vec![BlendMode::Normal];
    let mut clip_stack = vec![Rect::new(0.0, 0.0, bw as f32, bh as f32)];

    let mut composite_pixel = |px: u32, py: u32, src: Color, mode: BlendMode| {
        if src.a == 0 {
            return;
        }
        let idx = (py * bw + px) as usize;
        if alpha_buf[idx] == 0 {
            rgb_buf[idx] = src.to_rgb_u32();
            alpha_buf[idx] = src.a;
        } else {
            rgb_buf[idx] = crate::painter::blend::blend_pixel_mode(src, rgb_buf[idx], mode);
            let sa = src.a as u32;
            let da = alpha_buf[idx] as u32;
            alpha_buf[idx] = ((sa * 255 + da * (255 - sa) + 127) / 255).min(255) as u8;
        }
    };

    for cmd in bg_commands {
        let mode = *blend_stack.last().unwrap_or(&BlendMode::Normal);
        let cur_clip = *clip_stack
            .last()
            .unwrap_or(&Rect::new(0.0, 0.0, bw as f32, bh as f32));
        match cmd {
            DisplayCommand::PushBlendMode { mode } => blend_stack.push(*mode),
            DisplayCommand::PopBlendMode => {
                if blend_stack.len() > 1 {
                    blend_stack.pop();
                }
            }
            DisplayCommand::PushClip { rect } => {
                let local = Rect::new(rect.x() - ox, rect.y() - oy, rect.width(), rect.height());
                clip_stack.push(intersect_rect(cur_clip, local));
            }
            DisplayCommand::PopClip => {
                if clip_stack.len() > 1 {
                    clip_stack.pop();
                }
            }
            DisplayCommand::FillRect { rect, color } => {
                let local = Rect::new(rect.x() - ox, rect.y() - oy, rect.width(), rect.height());
                let r = intersect_rect(cur_clip, local);
                let x0 = r.x().floor().max(0.0) as u32;
                let y0 = r.y().floor().max(0.0) as u32;
                let x1 = (r.right().ceil() as u32).min(bw);
                let y1 = (r.bottom().ceil() as u32).min(bh);
                for py in y0..y1 {
                    for px in x0..x1 {
                        composite_pixel(px, py, *color, mode);
                    }
                }
            }
            DisplayCommand::FillGradient {
                rect,
                gradient,
                opacity,
                ..
            } => {
                let gw = rect.width().ceil().max(1.0) as u32;
                let gh = rect.height().ceil().max(1.0) as u32;
                let grad_px = gradient.rasterize(gw, gh);
                let local = Rect::new(rect.x() - ox, rect.y() - oy, rect.width(), rect.height());
                let r = intersect_rect(cur_clip, local);
                let x0 = r.x().floor().max(0.0) as u32;
                let y0 = r.y().floor().max(0.0) as u32;
                let x1 = (r.right().ceil() as u32).min(bw);
                let y1 = (r.bottom().ceil() as u32).min(bh);
                for py in y0..y1 {
                    let gy = ((py as f32 - local.y()) * gh as f32 / local.height().max(1.0))
                        .clamp(0.0, (gh - 1) as f32) as u32;
                    for px in x0..x1 {
                        let gx = ((px as f32 - local.x()) * gw as f32 / local.width().max(1.0))
                            .clamp(0.0, (gw - 1) as f32) as u32;
                        let p = grad_px[(gy * gw + gx) as usize];
                        let a = ((((p >> 24) & 0xFF) as f32) * opacity)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        let c = Color::rgba(
                            ((p >> 16) & 0xFF) as u8,
                            ((p >> 8) & 0xFF) as u8,
                            (p & 0xFF) as u8,
                            a,
                        );
                        composite_pixel(px, py, c, mode);
                    }
                }
            }
            DisplayCommand::DrawImage {
                x: ix,
                y: iy,
                width: iw,
                height: ih,
                src_width,
                src_height,
                pixels,
            } => {
                let pw = if *src_width > 0 {
                    *src_width
                } else {
                    (*iw).round().max(1.0) as u32
                };
                let ph = if *src_height > 0 {
                    *src_height
                } else {
                    (*ih).round().max(1.0) as u32
                };
                let local = Rect::new(ix - ox, iy - oy, *iw, *ih);
                let r = intersect_rect(cur_clip, local);
                let x0 = r.x().floor().max(0.0) as u32;
                let y0 = r.y().floor().max(0.0) as u32;
                let x1 = (r.right().ceil() as u32).min(bw);
                let y1 = (r.bottom().ceil() as u32).min(bh);
                for py in y0..y1 {
                    let sy = ((py as f32 - local.y()) * ph as f32 / local.height().max(1.0))
                        .clamp(0.0, (ph - 1) as f32) as u32;
                    for px in x0..x1 {
                        let sx = ((px as f32 - local.x()) * pw as f32 / local.width().max(1.0))
                            .clamp(0.0, (pw - 1) as f32) as u32;
                        let idx = (sy * pw + sx) as usize;
                        if let Some(&p) = pixels.get(idx) {
                            let a = ((p >> 24) & 0xFF) as u8;
                            let eff_a = if a == 0 && p != 0 { 255 } else { a };
                            let c = Color::rgba(
                                ((p >> 16) & 0xFF) as u8,
                                ((p >> 8) & 0xFF) as u8,
                                (p & 0xFF) as u8,
                                eff_a,
                            );
                            composite_pixel(px, py, c, mode);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    for i in 0..total {
        if fg_color.a > 0 {
            if alpha_buf[i] == 0 {
                rgb_buf[i] = fg_color.to_rgb_u32();
                alpha_buf[i] = fg_color.a;
            } else {
                rgb_buf[i] = crate::painter::blend::blend_pixel(fg_color, rgb_buf[i]);
                let sa = fg_color.a as u32;
                let da = alpha_buf[i] as u32;
                alpha_buf[i] = ((sa * 255 + da * (255 - sa) + 127) / 255).min(255) as u8;
            }
        }
        rgb_buf[i] = ((alpha_buf[i] as u32) << 24) | (rgb_buf[i] & 0x00FF_FFFF);
    }

    let fm = font_manager();
    fm.rasterize_text_bitmap_clipped(
        buffer,
        buf_width,
        buf_height,
        x.round() as i32,
        y.round() as i32,
        text,
        &rgb_buf,
        bg_rect,
        bw,
        bh,
        font_size,
        weight,
        family,
        style,
        letter_spacing,
        active_clip,
    );
}
