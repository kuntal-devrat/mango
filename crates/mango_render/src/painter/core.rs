//! Main painter rasterization loop and command dispatcher.

use mango_core::Rect;

use crate::damage::DamageRegion;
use crate::display_list::{DisplayCommand, DisplayList};
use crate::painter::affine::{
    IDENTITY, apply_matrix, blit_image_transformed, concat_matrix, fill_rect_transformed,
    is_identity, is_pure_translation, transformed_bounds,
};
use crate::painter::blend::fill_rect_mode;
use crate::painter::borders::{draw_border_image, paint_border};
use crate::painter::effects::{apply_filter_to_rect, restore_outside_clip_path, snapshot_rect};
use crate::painter::image::blit_image;
use crate::painter::shadows::{paint_box_shadow, paint_text_shadow};
use crate::painter::shape_mask::{ShapeMaskLayer, paint_styled_border, restore_outside_shape_mask};
use crate::painter::shapes::{
    RoundedClipSnapshot, draw_line_segment, fill_gradient, fill_rounded_rect, intersect_rect,
    restore_outside_rounded_corners, snapshot_corners,
};
use crate::painter::text::{paint_text, paint_text_with_gradient};

/// Rasterizes a [`DisplayList`] into a pixel buffer.
///
/// The buffer is a flat `&mut [u32]` in canonical `0xAARRGGBB` format
/// (alpha in the high byte; fully opaque = `0xFFRRGGBB`) with the given
/// width and height.
pub fn paint(display_list: &DisplayList, buffer: &mut [u32], buf_width: u32, buf_height: u32) {
    paint_with_transform_and_clip(
        display_list,
        buffer,
        buf_width,
        buf_height,
        Rect::new(0.0, 0.0, buf_width as f32, buf_height as f32),
        IDENTITY,
    );
}

/// Rasterizes only the damaged areas of a [`DisplayList`] into a pixel buffer.
pub fn paint_damage(
    display_list: &DisplayList,
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    damage: &DamageRegion,
) {
    if damage.is_empty() {
        return;
    }
    for rect in damage.rects() {
        paint_with_transform_and_clip(display_list, buffer, buf_width, buf_height, *rect, IDENTITY);
    }
}

/// Rasterizes a [`DisplayList`] restricted to a specified clipping rectangle.
///
/// Commands outside the bounding box of `clip_rect` are skipped, minimizing
/// rasterization cost during localized damage repairs and tile generation.
pub fn paint_with_clip(
    display_list: &DisplayList,
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    clip_rect: Rect,
) {
    paint_with_transform_and_clip(
        display_list,
        buffer,
        buf_width,
        buf_height,
        clip_rect,
        IDENTITY,
    );
}

/// Rasterizes a [`DisplayList`] with an initial transform and clipping rectangle.
///
/// Enables zero-copy rasterization of scrolled layers and tile grids without
/// mutating, re-building, or cloning command buffers.
pub fn paint_with_transform_and_clip(
    display_list: &DisplayList,
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    clip_rect: Rect,
    initial_transform: [f32; 6],
) {
    paint_commands_with_transform_and_clip(
        display_list.as_slice(),
        buffer,
        buf_width,
        buf_height,
        clip_rect,
        initial_transform,
    );
}

fn paint_commands_with_transform_and_clip(
    commands: &[DisplayCommand],
    buffer: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    clip_rect: Rect,
    initial_transform: [f32; 6],
) {
    let surface_clip = Rect::new(0.0, 0.0, buf_width as f32, buf_height as f32);
    let default_clip = intersect_rect(surface_clip, clip_rect);
    if default_clip.width() <= 0.0 || default_clip.height() <= 0.0 {
        return;
    }

    let mut clip_stack: smallvec::SmallVec<[Rect; 8]> = smallvec::SmallVec::new();
    let mut rounded_clip_stack: smallvec::SmallVec<[Option<RoundedClipSnapshot>; 4]> =
        smallvec::SmallVec::new();
    let mut transform_stack: smallvec::SmallVec<[[f32; 6]; 4]> = smallvec::SmallVec::new();
    if !is_identity(initial_transform) {
        transform_stack.push(initial_transform);
    }
    let mut blend_mode_stack: smallvec::SmallVec<[mango_css::values::BlendMode; 4]> =
        smallvec::SmallVec::new();
    let mut filter_stack: smallvec::SmallVec<[(Vec<mango_css::values::FilterFunction>, Rect); 2]> =
        smallvec::SmallVec::new();
    let mut clip_path_stack: smallvec::SmallVec<
        [(mango_css::values::ClipPath, Rect, Vec<u32>); 2],
    > = smallvec::SmallVec::new();
    let mut shape_mask_stack: smallvec::SmallVec<[Option<ShapeMaskLayer>; 2]> =
        smallvec::SmallVec::new();

    let mut cmd_idx = 0usize;
    while cmd_idx < commands.len() {
        let command = &commands[cmd_idx];
        cmd_idx += 1;
        let active_clip = clip_stack.last().copied().unwrap_or(default_clip);
        let transform = transform_stack.last().copied().unwrap_or(IDENTITY);
        let active_blend = blend_mode_stack
            .last()
            .copied()
            .unwrap_or(mango_css::values::BlendMode::Normal);

        // Fast bounding box culling: skip drawing commands that cannot touch active_clip
        if let Some(bounds) = command.bounds() {
            let eff_bounds = if is_identity(transform) {
                Some(bounds)
            } else if let Some((tx, ty)) = is_pure_translation(transform) {
                Some(Rect::new(
                    bounds.x() + tx,
                    bounds.y() + ty,
                    bounds.width(),
                    bounds.height(),
                ))
            } else {
                None
            };
            if let Some(b) = eff_bounds
                && !b.intersects(&active_clip)
            {
                continue;
            }
        }

        match command {
            DisplayCommand::PushClip { rect } => {
                let current = clip_stack.last().copied().unwrap_or(default_clip);
                let eff_rect = if is_identity(transform) {
                    *rect
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    Rect::new(rect.x() + tx, rect.y() + ty, rect.width(), rect.height())
                } else {
                    transformed_bounds(rect, transform)
                };
                let intersected = intersect_rect(current, eff_rect);
                clip_stack.push(intersected);
                rounded_clip_stack.push(None);
            }
            DisplayCommand::PushClipRoundedRect { rect, radii } => {
                let current = clip_stack.last().copied().unwrap_or(default_clip);
                let eff_rect = if is_identity(transform) {
                    *rect
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    Rect::new(rect.x() + tx, rect.y() + ty, rect.width(), rect.height())
                } else {
                    transformed_bounds(rect, transform)
                };
                let intersected = intersect_rect(current, eff_rect);
                clip_stack.push(intersected);
                let rounded = if radii.iter().any(|&r| r > 0.0) {
                    let snapshot =
                        snapshot_corners(buffer, buf_width, buf_height, &eff_rect, *radii);
                    Some(snapshot)
                } else {
                    None
                };
                rounded_clip_stack.push(rounded);
            }
            DisplayCommand::PopClip => {
                clip_stack.pop();
                if let Some(Some(snapshot)) = rounded_clip_stack.pop() {
                    restore_outside_rounded_corners(
                        buffer,
                        buf_width,
                        buf_height,
                        &snapshot,
                        active_clip,
                    );
                }
            }
            DisplayCommand::PushTransform { matrix } => {
                transform_stack.push(concat_matrix(transform, *matrix));
            }
            DisplayCommand::PopTransform => {
                transform_stack.pop();
            }
            DisplayCommand::FillGradient {
                rect,
                gradient,
                radii,
                opacity,
            } => {
                fill_gradient(
                    buffer,
                    buf_width,
                    buf_height,
                    rect,
                    gradient,
                    *radii,
                    *opacity,
                    active_clip,
                    transform,
                );
            }
            DisplayCommand::DrawTextShadow {
                text,
                x,
                y,
                color,
                font_size,
                weight,
                family,
                style,
                blur_radius,
                letter_spacing,
            } => {
                let (eff_x, eff_y) = if is_identity(transform) {
                    (*x, *y)
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    (*x + tx, *y + ty)
                } else {
                    apply_matrix(transform, *x, *y)
                };
                paint_text_shadow(
                    buffer,
                    buf_width,
                    buf_height,
                    text,
                    eff_x,
                    eff_y,
                    *color,
                    *font_size,
                    *weight,
                    *family,
                    *style,
                    *blur_radius,
                    *letter_spacing,
                    active_clip,
                );
            }
            DisplayCommand::FillRect { rect, color } => {
                let eff_rect = if is_identity(transform) {
                    *rect
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    Rect::new(rect.x() + tx, rect.y() + ty, rect.width(), rect.height())
                } else {
                    fill_rect_transformed(
                        buffer,
                        buf_width,
                        buf_height,
                        rect,
                        *color,
                        None,
                        active_clip,
                        transform,
                        active_blend,
                    );
                    continue;
                };
                let r = intersect_rect(active_clip, eff_rect);
                if r.width() > 0.0 && r.height() > 0.0 {
                    let x0 = r.x().round() as i32;
                    let y0 = r.y().round() as i32;
                    let x1 = (r.x() + r.width()).round() as i32;
                    let y1 = (r.y() + r.height()).round() as i32;
                    let w = (x1 - x0).max(0) as u32;
                    let h = (y1 - y0).max(0) as u32;
                    if w > 0 && h > 0 {
                        fill_rect_mode(
                            buffer,
                            buf_width,
                            buf_height,
                            x0,
                            y0,
                            w,
                            h,
                            *color,
                            active_blend,
                        );
                    }
                }
            }
            DisplayCommand::FillRoundedRect { rect, color, radii } => {
                if is_identity(transform) {
                    fill_rounded_rect(
                        buffer,
                        buf_width,
                        buf_height,
                        rect,
                        *color,
                        *radii,
                        active_clip,
                        active_blend,
                    );
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    let moved =
                        Rect::new(rect.x() + tx, rect.y() + ty, rect.width(), rect.height());
                    fill_rounded_rect(
                        buffer,
                        buf_width,
                        buf_height,
                        &moved,
                        *color,
                        *radii,
                        active_clip,
                        active_blend,
                    );
                } else {
                    fill_rect_transformed(
                        buffer,
                        buf_width,
                        buf_height,
                        rect,
                        *color,
                        Some(*radii),
                        active_clip,
                        transform,
                        active_blend,
                    );
                }
            }
            DisplayCommand::DrawBoxShadow {
                rect,
                color,
                offset_x,
                offset_y,
                blur_radius,
                spread_radius,
                radii,
                inset,
            } => {
                let eff_rect = if is_identity(transform) {
                    *rect
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    Rect::new(rect.x() + tx, rect.y() + ty, rect.width(), rect.height())
                } else {
                    transformed_bounds(rect, transform)
                };
                paint_box_shadow(
                    buffer,
                    buf_width,
                    buf_height,
                    &eff_rect,
                    *color,
                    *offset_x,
                    *offset_y,
                    *blur_radius,
                    *spread_radius,
                    *radii,
                    *inset,
                    active_clip,
                    active_blend,
                );
            }
            DisplayCommand::DrawBorder {
                rect,
                color,
                widths,
                radii,
            } => {
                paint_border(
                    buffer,
                    buf_width,
                    buf_height,
                    rect,
                    *color,
                    widths,
                    radii,
                    active_clip,
                    transform,
                    active_blend,
                );
            }
            DisplayCommand::DrawText {
                text,
                x,
                y,
                color,
                font_size,
                weight,
                family,
                style,
                decoration,
                letter_spacing,
            } => {
                paint_text(
                    buffer,
                    buf_width,
                    buf_height,
                    text,
                    *x,
                    *y,
                    *color,
                    *font_size,
                    *weight,
                    *family,
                    *style,
                    *decoration,
                    *letter_spacing,
                    active_clip,
                    transform,
                    active_blend,
                );
            }
            DisplayCommand::DrawLine {
                x1,
                y1,
                x2,
                y2,
                color,
                thickness,
            } => {
                if color.a == 0 || *thickness <= 0.0 {
                    continue;
                }
                if is_identity(transform) {
                    draw_line_segment(
                        buffer,
                        buf_width,
                        buf_height,
                        *x1,
                        *y1,
                        *x2,
                        *y2,
                        *color,
                        *thickness,
                        active_clip,
                        active_blend,
                    );
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    draw_line_segment(
                        buffer,
                        buf_width,
                        buf_height,
                        *x1 + tx,
                        *y1 + ty,
                        *x2 + tx,
                        *y2 + ty,
                        *color,
                        *thickness,
                        active_clip,
                        active_blend,
                    );
                } else {
                    let (dx1, dy1) = apply_matrix(transform, *x1, *y1);
                    let (dx2, dy2) = apply_matrix(transform, *x2, *y2);
                    let sx = (transform[0] * transform[0] + transform[1] * transform[1]).sqrt();
                    let sy = (transform[2] * transform[2] + transform[3] * transform[3]).sqrt();
                    let mean_scale = ((sx + sy) * 0.5).max(0.0001);
                    draw_line_segment(
                        buffer,
                        buf_width,
                        buf_height,
                        dx1,
                        dy1,
                        dx2,
                        dy2,
                        *color,
                        *thickness * mean_scale,
                        active_clip,
                        active_blend,
                    );
                }
            }
            DisplayCommand::DrawImage {
                x,
                y,
                width,
                height,
                src_width,
                src_height,
                pixels,
            } => {
                if !is_identity(transform) {
                    if let Some((tx, ty)) = is_pure_translation(transform) {
                        blit_image(
                            buffer,
                            buf_width,
                            buf_height,
                            (*x + tx).round() as i32,
                            (*y + ty).round() as i32,
                            (*width).round() as u32,
                            (*height).round() as u32,
                            *src_width,
                            *src_height,
                            pixels,
                            active_clip,
                            active_blend,
                        );
                        continue;
                    }
                    blit_image_transformed(
                        buffer,
                        buf_width,
                        buf_height,
                        *x,
                        *y,
                        *width,
                        *height,
                        pixels,
                        active_clip,
                        transform,
                        active_blend,
                    );
                    continue;
                }
                blit_image(
                    buffer,
                    buf_width,
                    buf_height,
                    (*x).round() as i32,
                    (*y).round() as i32,
                    (*width).round() as u32,
                    (*height).round() as u32,
                    *src_width,
                    *src_height,
                    pixels,
                    active_clip,
                    active_blend,
                );
            }
            DisplayCommand::PushFilter { filters, rect } => {
                let eff_rect = if is_identity(transform) {
                    *rect
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    Rect::new(rect.x() + tx, rect.y() + ty, rect.width(), rect.height())
                } else {
                    transformed_bounds(rect, transform)
                };
                filter_stack.push((filters.clone(), eff_rect));
            }
            DisplayCommand::PopFilter => {
                if let Some((filters, rect)) = filter_stack.pop() {
                    apply_filter_to_rect(buffer, buf_width, buf_height, &rect, &filters);
                }
            }
            DisplayCommand::PushBackdropFilter { filters, rect } => {
                let eff_rect = if is_identity(transform) {
                    *rect
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    Rect::new(rect.x() + tx, rect.y() + ty, rect.width(), rect.height())
                } else {
                    transformed_bounds(rect, transform)
                };
                apply_filter_to_rect(buffer, buf_width, buf_height, &eff_rect, filters);
            }
            DisplayCommand::PopBackdropFilter => {}
            DisplayCommand::PushBlendMode { mode } => {
                blend_mode_stack.push(*mode);
            }
            DisplayCommand::PopBlendMode => {
                blend_mode_stack.pop();
            }
            DisplayCommand::PushClipPath { clip_path, rect } => {
                let eff_rect = if is_identity(transform) {
                    *rect
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    Rect::new(rect.x() + tx, rect.y() + ty, rect.width(), rect.height())
                } else {
                    transformed_bounds(rect, transform)
                };
                let snapshot = snapshot_rect(buffer, buf_width, buf_height, &eff_rect);
                clip_path_stack.push((*clip_path.clone(), eff_rect, snapshot));
            }
            DisplayCommand::PopClipPath => {
                if let Some((clip_path, rect, snapshot)) = clip_path_stack.pop() {
                    restore_outside_clip_path(
                        buffer,
                        buf_width,
                        buf_height,
                        &rect,
                        active_clip,
                        &clip_path,
                        &snapshot,
                    );
                }
            }
            DisplayCommand::DrawStyledBorder {
                geometry,
                side_colors,
                ..
            } => {
                paint_styled_border(
                    buffer,
                    buf_width,
                    buf_height,
                    geometry,
                    *side_colors,
                    active_clip,
                    transform,
                );
            }
            DisplayCommand::PushShapeMask { geometry, mode } => {
                let raw_bounds = geometry.mask_bounds();
                let eff_bounds = if is_identity(transform) {
                    raw_bounds
                } else {
                    transformed_bounds(&raw_bounds, transform)
                };
                let ox = (eff_bounds.x().floor() as i32)
                    .max(active_clip.x().floor() as i32)
                    .max(0) as usize;
                let oy = (eff_bounds.y().floor() as i32)
                    .max(active_clip.y().floor() as i32)
                    .max(0) as usize;
                let ex = ((eff_bounds.right().ceil() as i32)
                    .min(active_clip.right().ceil() as i32)
                    .min(buf_width as i32))
                .max(0) as usize;
                let ey = ((eff_bounds.bottom().ceil() as i32)
                    .min(active_clip.bottom().ceil() as i32)
                    .min(buf_height as i32))
                .max(0) as usize;
                if ex > ox && ey > oy {
                    let mw = ex - ox;
                    let mh = ey - oy;
                    let bw = buf_width as usize;
                    let mut snapshot = Vec::with_capacity(mw * mh);
                    for py_i in oy..ey {
                        let start_idx = py_i * bw + ox;
                        snapshot.extend_from_slice(&buffer[start_idx..start_idx + mw]);
                    }
                    clip_stack.push(Rect::new(ox as f32, oy as f32, mw as f32, mh as f32));
                    shape_mask_stack.push(Some(ShapeMaskLayer {
                        ox,
                        oy,
                        width: mw,
                        height: mh,
                        snapshot,
                        geometry: geometry.clone(),
                        mode: mode.clone(),
                        transform,
                    }));
                } else {
                    clip_stack.push(Rect::new(0.0, 0.0, 0.0, 0.0));
                    shape_mask_stack.push(None);
                }
            }
            DisplayCommand::PopShapeMask => {
                let prev_clip = clip_stack.pop().unwrap_or(active_clip);
                if let Some(Some(layer)) = shape_mask_stack.pop() {
                    restore_outside_shape_mask(buffer, buf_width, buf_height, &layer, prev_clip);
                }
            }
            DisplayCommand::DrawBorderImage {
                rect,
                pixels,
                img_width,
                img_height,
                slice,
                widths,
                repeat_h,
                repeat_v,
                fill,
            } => {
                draw_border_image(
                    buffer,
                    buf_width,
                    buf_height,
                    rect,
                    pixels,
                    *img_width,
                    *img_height,
                    *slice,
                    *widths,
                    *repeat_h,
                    *repeat_v,
                    *fill,
                    active_clip,
                    transform,
                );
            }
            DisplayCommand::DrawTextWithGradient {
                text,
                x,
                y,
                gradient,
                gradient_rect,
                font_size,
                weight,
                family,
                style,
                decoration: _,
                letter_spacing,
            } => {
                let (eff_x, eff_y) = if is_identity(transform) {
                    (*x, *y)
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    (*x + tx, *y + ty)
                } else {
                    apply_matrix(transform, *x, *y)
                };
                let eff_rect = if is_identity(transform) {
                    *gradient_rect
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    Rect::new(
                        gradient_rect.x() + tx,
                        gradient_rect.y() + ty,
                        gradient_rect.width(),
                        gradient_rect.height(),
                    )
                } else {
                    transformed_bounds(gradient_rect, transform)
                };
                paint_text_with_gradient(
                    buffer,
                    buf_width,
                    buf_height,
                    text,
                    eff_x,
                    eff_y,
                    gradient,
                    eff_rect,
                    *font_size,
                    *weight,
                    *family,
                    *style,
                    *letter_spacing,
                    active_clip,
                );
            }
            DisplayCommand::DrawTextClipped {
                text,
                x,
                y,
                bg_rect,
                bg_commands,
                fg_color,
                font_size,
                weight,
                family,
                style,
                decoration: _,
                letter_spacing,
            } => {
                let (eff_x, eff_y) = if is_identity(transform) {
                    (*x, *y)
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    (*x + tx, *y + ty)
                } else {
                    apply_matrix(transform, *x, *y)
                };
                let eff_rect = if is_identity(transform) {
                    *bg_rect
                } else if let Some((tx, ty)) = is_pure_translation(transform) {
                    Rect::new(
                        bg_rect.x() + tx,
                        bg_rect.y() + ty,
                        bg_rect.width(),
                        bg_rect.height(),
                    )
                } else {
                    transformed_bounds(bg_rect, transform)
                };
                crate::painter::text::paint_text_clipped(
                    buffer,
                    buf_width,
                    buf_height,
                    text,
                    eff_x,
                    eff_y,
                    eff_rect,
                    bg_commands,
                    *fg_color,
                    *font_size,
                    *weight,
                    *family,
                    *style,
                    *letter_spacing,
                    active_clip,
                );
            }
        }
    }
}
