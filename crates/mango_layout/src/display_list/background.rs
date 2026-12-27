use mango_core::{Color, Rect};
use mango_css::computed::ComputedStyle;
use mango_css::values::{
    BackgroundClip, BackgroundOrigin, BackgroundRepeat, BackgroundSize, CornerShape, Length,
};

use mango_paint::{DisplayCommand, DisplayList, ShapeMaskMode};

use crate::box_tree::LayoutBox;

use super::borders::build_border_clip_geometry;
use super::text::collect_clip_text_runs;
use super::types::{apply_opacity, lookup_image_cached};

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_background(
    box_node: &LayoutBox,
    style: Option<&ComputedStyle>,
    border_box: Rect,
    pad_box: Rect,
    content_box: Rect,
    opacity: f32,
    scroll_x: f32,
    scroll_y: f32,
    ignore_clip_text: bool,
    list: &mut DisplayList,
) {
    // 0. Paint Box Shadow (before background)
    // Multiple shadows paint back-to-front (first shadow painted on top per CSS specs).
    if let Some(s) = style {
        let shadows = s.all_box_shadows();
        if !shadows.is_empty() {
            let shadow_base_rect = Rect::new(
                border_box.x(),
                border_box.y(),
                border_box.width(),
                border_box.height(),
            );
            if shadow_base_rect.width() > 0.0 && shadow_base_rect.height() > 0.0 {
                let radii =
                    s.border_radius_with_size(shadow_base_rect.width(), shadow_base_rect.height());
                for bs in shadows.iter().rev() {
                    let shadow_color = apply_opacity(bs.color, opacity);
                    list.push(DisplayCommand::DrawBoxShadow {
                        rect: shadow_base_rect,
                        color: shadow_color,
                        offset_x: bs.offset_x,
                        offset_y: bs.offset_y,
                        blur_radius: bs.blur_radius,
                        spread_radius: bs.spread_radius,
                        radii,
                        inset: bs.inset,
                    });
                }
            }
        }
    }

    // Modal dialog / popover backdrop: dimming overlay covering viewport
    let is_modal_dialog = box_node.tag_name.as_deref() == Some("dialog")
        && box_node.get_attribute("open").is_some()
        && box_node.get_attribute("data-mango-modal") == Some("true");
    let is_auto_popover = box_node.get_attribute("data-mango-popover-open") == Some("true")
        || box_node.get_attribute(":popover-open") == Some("true");

    if is_modal_dialog || is_auto_popover {
        let is_backdrop_hidden = box_node
            .get_attribute("_mango_backdrop_visibility")
            .is_some_and(|v| v.eq_ignore_ascii_case("Hidden"));
        if !is_backdrop_hidden {
            let custom_backdrop = box_node
                .get_attribute("_mango_backdrop_bg")
                .and_then(mango_css::values::Value::parse_color);
            let backdrop_rect = Rect::new(0.0, 0.0, 100_000.0, 100_000.0);
            let default_color = if is_modal_dialog {
                Color::rgba(0, 0, 0, 102) // 0.4 dimming backdrop
            } else {
                Color::TRANSPARENT // Popovers have transparent backdrop by default (WHATWG HTML § 15.3.3)
            };
            let backdrop_color = custom_backdrop.unwrap_or(default_color);
            if backdrop_color != Color::TRANSPARENT && backdrop_color.a > 0 {
                list.push(DisplayCommand::FillRect {
                    rect: backdrop_rect,
                    color: backdrop_color,
                });
            }
        }
    }

    let resolve_origin_rect = |origin: BackgroundOrigin| -> Rect {
        match origin {
            BackgroundOrigin::BorderBox => border_box,
            BackgroundOrigin::PaddingBox => pad_box,
            BackgroundOrigin::ContentBox => content_box,
        }
    };

    if let Some(s) = style
        && s.is_visible()
        && (ignore_clip_text || s.background_clip != BackgroundClip::Text)
    {
        let geom = build_border_clip_geometry(box_node, s, border_box, pad_box, content_box);
        let geom_bounds = geom.mask_bounds();
        let has_custom_corners = geom
            .corner_shapes
            .iter()
            .any(|c| !matches!(c, CornerShape::Round));
        let has_border_shape = s.border_shape().is_some();

        let resolve_clip_rect = |clip: BackgroundClip| -> Rect {
            match clip {
                BackgroundClip::BorderBox => {
                    if has_border_shape {
                        geom_bounds
                    } else {
                        border_box
                    }
                }
                BackgroundClip::PaddingBox => {
                    if has_border_shape {
                        geom_bounds
                    } else {
                        pad_box
                    }
                }
                BackgroundClip::ContentBox => {
                    if has_border_shape {
                        geom_bounds
                    } else {
                        content_box
                    }
                }
                BackgroundClip::Text => {
                    if ignore_clip_text {
                        border_box
                    } else {
                        Rect::new(0.0, 0.0, 0.0, 0.0)
                    }
                }
                BackgroundClip::BorderArea | BackgroundClip::BorderAreaText => geom_bounds,
            }
        };

        let mask_mode_for_clip = |clip: BackgroundClip| -> Option<ShapeMaskMode> {
            match clip {
                BackgroundClip::BorderArea => Some(ShapeMaskMode::BorderArea),
                BackgroundClip::BorderAreaText => {
                    if ignore_clip_text {
                        Some(ShapeMaskMode::BorderArea)
                    } else {
                        let dx = border_box.x() - box_node.dimensions.border_box().x();
                        let dy = border_box.y() - box_node.dimensions.border_box().y();
                        let mut runs = Vec::new();
                        collect_clip_text_runs(box_node, dx, dy, &mut runs);
                        Some(ShapeMaskMode::BorderAreaUnionText { runs })
                    }
                }
                BackgroundClip::BorderBox if has_custom_corners || has_border_shape => {
                    Some(ShapeMaskMode::BorderBox)
                }
                BackgroundClip::PaddingBox if has_custom_corners || has_border_shape => {
                    Some(ShapeMaskMode::PaddingBox)
                }
                BackgroundClip::ContentBox if has_custom_corners || has_border_shape => {
                    Some(ShapeMaskMode::ContentBox)
                }
                _ => None,
            }
        };

        let bg_color = apply_opacity(s.background_color, opacity);
        let base_rect = resolve_clip_rect(s.background_clip);
        if s.mask_image().is_none()
            && bg_color != Color::TRANSPARENT
            && bg_color.a > 0
            && base_rect.width() > 0.0
            && base_rect.height() > 0.0
        {
            if let Some(mode) = mask_mode_for_clip(s.background_clip) {
                list.push(DisplayCommand::PushShapeMask {
                    geometry: Box::new(geom.clone()),
                    mode,
                });
                list.push(DisplayCommand::FillRect {
                    rect: base_rect,
                    color: bg_color,
                });
                list.push(DisplayCommand::PopShapeMask);
            } else if s.has_border_radius()
                && (s.background_clip == BackgroundClip::BorderBox
                    || s.background_clip == BackgroundClip::PaddingBox)
            {
                list.push(DisplayCommand::FillRoundedRect {
                    rect: base_rect,
                    color: bg_color,
                    radii: s.border_radius_with_size(base_rect.width(), base_rect.height()),
                });
            } else {
                list.push(DisplayCommand::FillRect {
                    rect: base_rect,
                    color: bg_color,
                });
            }
        }

        // Multi-layered or single background (bottom-to-top)
        if s.is_visible() && !s.background_layers.is_empty() {
            for layer in s.background_layers.iter().rev() {
                if !ignore_clip_text && layer.clip == BackgroundClip::Text {
                    continue;
                }
                let target_rect = resolve_clip_rect(layer.clip);
                if target_rect.width() <= 0.0 || target_rect.height() <= 0.0 {
                    continue;
                }
                let origin_rect = resolve_origin_rect(layer.origin);
                let mask_mode = mask_mode_for_clip(layer.clip);
                let has_mask = mask_mode.is_some();
                if let Some(mode) = mask_mode {
                    list.push(DisplayCommand::PushShapeMask {
                        geometry: Box::new(geom.clone()),
                        mode,
                    });
                }

                let layer_blend = if layer.blend_mode != mango_css::values::BlendMode::Normal
                    || !s.background_blend_modes().is_empty()
                {
                    layer.blend_mode
                } else {
                    s.background_blend_mode()
                };
                if let Some(gradient) = &layer.gradient {
                    let blend = !has_mask && layer_blend != mango_css::values::BlendMode::Normal;
                    if blend {
                        list.push(DisplayCommand::PushBlendMode { mode: layer_blend });
                    }
                    let mut resolved_grad = (**gradient).clone();
                    resolved_grad.resolve_current_color(s.color);
                    let radii = if !has_mask
                        && s.has_border_radius()
                        && layer.clip == BackgroundClip::BorderBox
                    {
                        s.border_radius_with_size(target_rect.width(), target_rect.height())
                    } else {
                        [0.0; 4]
                    };
                    emit_gradient_in_box(
                        origin_rect,
                        target_rect,
                        layer.size,
                        layer.position,
                        layer.repeat,
                        resolved_grad,
                        radii,
                        opacity,
                        has_mask,
                        list,
                    );
                    if blend {
                        list.push(DisplayCommand::PopBlendMode);
                    }
                }

                if let Some(bg_url) = &layer.image {
                    paint_background_image_layer(
                        bg_url,
                        origin_rect,
                        target_rect,
                        layer.size,
                        layer.position,
                        layer.repeat,
                        layer.attachment,
                        if has_mask {
                            mango_css::values::BlendMode::Normal
                        } else {
                            layer_blend
                        },
                        scroll_x,
                        scroll_y,
                        list,
                    );
                }
                if has_mask {
                    list.push(DisplayCommand::PopShapeMask);
                }
            }
        } else {
            // Fall back to single gradient
            if let Some(gradient) = s.background_gradient() {
                let target_rect = resolve_clip_rect(s.background_clip);
                if target_rect.width() > 0.0 && target_rect.height() > 0.0 {
                    let origin_rect = resolve_origin_rect(s.background_origin);
                    let mask_mode = mask_mode_for_clip(s.background_clip);
                    let has_mask = mask_mode.is_some();
                    if let Some(mode) = mask_mode {
                        list.push(DisplayCommand::PushShapeMask {
                            geometry: Box::new(geom.clone()),
                            mode,
                        });
                    }
                    let blend = !has_mask
                        && s.background_blend_mode() != mango_css::values::BlendMode::Normal;
                    if blend {
                        list.push(DisplayCommand::PushBlendMode {
                            mode: s.background_blend_mode(),
                        });
                    }
                    let mut resolved_grad = gradient.clone();
                    resolved_grad.resolve_current_color(s.color);
                    let radii = if !has_mask && s.has_border_radius() {
                        s.border_radius_with_size(target_rect.width(), target_rect.height())
                    } else {
                        [0.0; 4]
                    };
                    emit_gradient_in_box(
                        origin_rect,
                        target_rect,
                        s.background_size,
                        s.background_position,
                        s.background_repeat,
                        resolved_grad,
                        radii,
                        opacity,
                        has_mask,
                        list,
                    );
                    if blend {
                        list.push(DisplayCommand::PopBlendMode);
                    }
                    if has_mask {
                        list.push(DisplayCommand::PopShapeMask);
                    }
                }
            }

            // Fall back to single background image
            if let Some(bg_url) = &s.background_image {
                let target_rect = resolve_clip_rect(s.background_clip);
                if target_rect.width() > 0.0 && target_rect.height() > 0.0 {
                    let origin_rect = resolve_origin_rect(s.background_origin);
                    let mask_mode = mask_mode_for_clip(s.background_clip);
                    let has_mask = mask_mode.is_some();
                    if let Some(mode) = mask_mode {
                        list.push(DisplayCommand::PushShapeMask {
                            geometry: Box::new(geom.clone()),
                            mode,
                        });
                    }
                    paint_background_image_layer(
                        bg_url,
                        origin_rect,
                        target_rect,
                        s.background_size,
                        s.background_position,
                        s.background_repeat,
                        s.background_attachment,
                        if has_mask {
                            mango_css::values::BlendMode::Normal
                        } else {
                            s.background_blend_mode()
                        },
                        scroll_x,
                        scroll_y,
                        list,
                    );
                    if has_mask {
                        list.push(DisplayCommand::PopShapeMask);
                    }
                }
            }
        }
    }

    // 1c. Paint Masked Background (CSS mask-image / -webkit-mask-image)
    if let Some(s) = style
        && let Some(mask_url) = &s.mask_image()
        && pad_box.width() > 0.0
        && pad_box.height() > 0.0
    {
        let pad_w = pad_box.width();
        let pad_h = pad_box.height();
        if let Some(img) = lookup_image_cached(mask_url) {
            let mask_size = s.mask_size().unwrap_or(s.background_size);
            let (draw_w, draw_h) = match mask_size {
                mango_css::values::BackgroundSize::Auto => (img.width as f32, img.height as f32),
                mango_css::values::BackgroundSize::Cover => {
                    let scale = (pad_w / img.width as f32).max(pad_h / img.height as f32);
                    (img.width as f32 * scale, img.height as f32 * scale)
                }
                mango_css::values::BackgroundSize::Contain => {
                    let scale = (pad_w / img.width as f32).min(pad_h / img.height as f32);
                    (img.width as f32 * scale, img.height as f32 * scale)
                }
                mango_css::values::BackgroundSize::Explicit(w, h) => {
                    let is_w_auto = matches!(w, mango_css::values::Length::Auto);
                    let is_h_auto = matches!(h, mango_css::values::Length::Auto);
                    let img_w = img.width as f32;
                    let img_h = img.height as f32;

                    if is_w_auto && is_h_auto {
                        (img_w, img_h)
                    } else if is_w_auto {
                        let height_px = match h {
                            mango_css::values::Length::Px(px) => px,
                            mango_css::values::Length::Percent(p) => pad_h * p / 100.0,
                            _ => img_h,
                        };
                        let width_px = if img_h > 0.0 {
                            height_px * (img_w / img_h)
                        } else {
                            img_w
                        };
                        (width_px, height_px)
                    } else if is_h_auto {
                        let width_px = match w {
                            mango_css::values::Length::Px(px) => px,
                            mango_css::values::Length::Percent(p) => pad_w * p / 100.0,
                            _ => img_w,
                        };
                        let height_px = if img_w > 0.0 {
                            width_px * (img_h / img_w)
                        } else {
                            img_h
                        };
                        (width_px, height_px)
                    } else {
                        let width_px = match w {
                            mango_css::values::Length::Px(px) => px,
                            mango_css::values::Length::Percent(p) => pad_w * p / 100.0,
                            _ => img_w,
                        };
                        let height_px = match h {
                            mango_css::values::Length::Px(px) => px,
                            mango_css::values::Length::Percent(p) => pad_h * p / 100.0,
                            _ => img_h,
                        };
                        (width_px, height_px)
                    }
                }
            };

            let target_w = draw_w.max(1.0);
            let target_h = draw_h.max(1.0);
            let resized = img.resize(target_w as u32, target_h as u32);

            let mask_pos = s.mask_position().unwrap_or(s.background_position);
            let origin_x = match mask_pos.0 {
                mango_css::values::Length::Px(px) => pad_box.x() + px,
                mango_css::values::Length::Percent(p) => pad_box.x() + (pad_w - draw_w) * p / 100.0,
                _ => pad_box.x() + (pad_w - draw_w) / 2.0,
            };
            let origin_y = match mask_pos.1 {
                mango_css::values::Length::Px(px) => pad_box.y() + px,
                mango_css::values::Length::Percent(p) => pad_box.y() + (pad_h - draw_h) * p / 100.0,
                _ => pad_box.y() + (pad_h - draw_h) / 2.0,
            };

            let tint = if s.background_color != Color::TRANSPARENT && s.background_color.a > 0 {
                apply_opacity(s.background_color, opacity)
            } else if s.color != Color::TRANSPARENT && s.color.a > 0 {
                apply_opacity(s.color, opacity)
            } else {
                apply_opacity(Color::BLACK, opacity)
            };

            let mut tinted_pixels = Vec::with_capacity(resized.pixels.len());
            for &pix in resized.pixels.iter() {
                let a = match s.mask_mode() {
                    mango_css::values::MaskMode::Luminance => {
                        let r = ((pix >> 16) & 0xFF) as f32;
                        let g = ((pix >> 8) & 0xFF) as f32;
                        let b = (pix & 0xFF) as f32;
                        (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0
                    }
                    _ => ((pix >> 24) & 0xFF) as f32 / 255.0,
                };
                if a <= 0.0 {
                    tinted_pixels.push(0);
                } else {
                    let final_a = (a * (tint.a as f32 / 255.0) * 255.0).round() as u32;
                    let out_pixel = (final_a << 24)
                        | ((tint.r as u32) << 16)
                        | ((tint.g as u32) << 8)
                        | (tint.b as u32);
                    tinted_pixels.push(out_pixel);
                }
            }

            list.push(DisplayCommand::DrawImage {
                x: origin_x,
                y: origin_y,
                width: target_w,
                height: target_h,
                src_width: resized.width,
                src_height: resized.height,
                pixels: tinted_pixels.into(),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_gradient_in_box(
    origin_rect: Rect,
    target_rect: Rect,
    bg_size: BackgroundSize,
    bg_position: (Length, Length),
    bg_repeat: BackgroundRepeat,
    gradient: mango_css::values::Gradient,
    radii: [f32; 4],
    opacity: f32,
    has_mask: bool,
    list: &mut DisplayList,
) {
    let ow = origin_rect.width().max(1.0);
    let oh = origin_rect.height().max(1.0);
    let (tile_w, tile_h) = match bg_size {
        BackgroundSize::Auto | BackgroundSize::Cover | BackgroundSize::Contain => (ow, oh),
        BackgroundSize::Explicit(w, h) => {
            let tw = match w {
                Length::Auto => ow,
                Length::Percent(p) => (ow * p / 100.0).max(1.0),
                _ => w.to_px_with_viewport(16.0, 16.0, ow, oh).max(1.0),
            };
            let th = match h {
                Length::Auto => oh,
                Length::Percent(p) => (oh * p / 100.0).max(1.0),
                _ => h.to_px_with_viewport(16.0, 16.0, ow, oh).max(1.0),
            };
            (tw, th)
        }
    };
    let gx = match bg_position.0 {
        Length::Auto => origin_rect.x(),
        len => origin_rect.x() + len.to_px_with_viewport(16.0, 16.0, ow - tile_w, oh - tile_h),
    };
    let gy = match bg_position.1 {
        Length::Auto => origin_rect.y(),
        len => origin_rect.y() + len.to_px_with_viewport(16.0, 16.0, oh - tile_h, oh - tile_h),
    };

    let same_rect = (gx - target_rect.x()).abs() < 0.01
        && (gy - target_rect.y()).abs() < 0.01
        && (tile_w - target_rect.width()).abs() < 0.01
        && (tile_h - target_rect.height()).abs() < 0.01;
    if bg_repeat == BackgroundRepeat::NoRepeat || same_rect {
        if !has_mask && !same_rect {
            list.push(DisplayCommand::PushClip { rect: target_rect });
        }
        list.push(DisplayCommand::FillGradient {
            rect: Rect::new(gx, gy, tile_w, tile_h),
            gradient: Box::new(gradient),
            radii,
            opacity,
        });
        if !has_mask && !same_rect {
            list.push(DisplayCommand::PopClip);
        }
        return;
    }

    if !has_mask {
        list.push(DisplayCommand::PushClip { rect: target_rect });
    }
    let mut start_x = gx;
    if matches!(
        bg_repeat,
        BackgroundRepeat::Repeat | BackgroundRepeat::RepeatX
    ) {
        while start_x > target_rect.x() {
            start_x -= tile_w;
        }
    }
    let mut start_y = gy;
    if matches!(
        bg_repeat,
        BackgroundRepeat::Repeat | BackgroundRepeat::RepeatY
    ) {
        while start_y > target_rect.y() {
            start_y -= tile_h;
        }
    }
    let max_x = if matches!(
        bg_repeat,
        BackgroundRepeat::Repeat | BackgroundRepeat::RepeatX
    ) {
        target_rect.right()
    } else {
        start_x + tile_w
    };
    let max_y = if matches!(
        bg_repeat,
        BackgroundRepeat::Repeat | BackgroundRepeat::RepeatY
    ) {
        target_rect.bottom()
    } else {
        start_y + tile_h
    };
    let mut cur_y = start_y;
    let mut tiles = 0usize;
    while cur_y < max_y && tiles < 512 {
        let mut cur_x = start_x;
        while cur_x < max_x && tiles < 512 {
            list.push(DisplayCommand::FillGradient {
                rect: Rect::new(cur_x, cur_y, tile_w, tile_h),
                gradient: Box::new(gradient.clone()),
                radii: [0.0; 4],
                opacity,
            });
            cur_x += tile_w;
            tiles += 1;
        }
        cur_y += tile_h;
    }
    if !has_mask {
        list.push(DisplayCommand::PopClip);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_background_image_layer(
    bg_url: &str,
    origin_rect: Rect,
    target_rect: Rect,
    bg_size: mango_css::values::BackgroundSize,
    bg_position: (mango_css::values::Length, mango_css::values::Length),
    bg_repeat: mango_css::values::BackgroundRepeat,
    bg_attachment: mango_css::values::BackgroundAttachment,
    blend_mode: mango_css::values::BlendMode,
    scroll_x: f32,
    scroll_y: f32,
    list: &mut DisplayList,
) {
    let blend = blend_mode != mango_css::values::BlendMode::Normal;
    if blend {
        list.push(DisplayCommand::PushBlendMode { mode: blend_mode });
    }
    let pad_w = origin_rect.width();
    let pad_h = origin_rect.height();

    if let Some(img) = lookup_image_cached(bg_url) {
        let (draw_w, draw_h) = match bg_size {
            mango_css::values::BackgroundSize::Auto => (img.width as f32, img.height as f32),
            mango_css::values::BackgroundSize::Cover => {
                let scale = (pad_w / img.width as f32).max(pad_h / img.height as f32);
                (img.width as f32 * scale, img.height as f32 * scale)
            }
            mango_css::values::BackgroundSize::Contain => {
                let scale = (pad_w / img.width as f32).min(pad_h / img.height as f32);
                (img.width as f32 * scale, img.height as f32 * scale)
            }
            mango_css::values::BackgroundSize::Explicit(w, h) => {
                let is_w_auto = matches!(w, mango_css::values::Length::Auto);
                let is_h_auto = matches!(h, mango_css::values::Length::Auto);
                let img_w = img.width as f32;
                let img_h = img.height as f32;

                if is_w_auto && is_h_auto {
                    (img_w, img_h)
                } else if is_w_auto {
                    let height_px = match h {
                        mango_css::values::Length::Px(px) => px,
                        mango_css::values::Length::Percent(p) => pad_h * p / 100.0,
                        _ => img_h,
                    };
                    let width_px = if img_h > 0.0 {
                        height_px * (img_w / img_h)
                    } else {
                        img_w
                    };
                    (width_px, height_px)
                } else if is_h_auto {
                    let width_px = match w {
                        mango_css::values::Length::Px(px) => px,
                        mango_css::values::Length::Percent(p) => pad_w * p / 100.0,
                        _ => img_w,
                    };
                    let height_px = if img_w > 0.0 {
                        width_px * (img_h / img_w)
                    } else {
                        img_h
                    };
                    (width_px, height_px)
                } else {
                    let width_px = match w {
                        mango_css::values::Length::Px(px) => px,
                        mango_css::values::Length::Percent(p) => pad_w * p / 100.0,
                        _ => img_w,
                    };
                    let height_px = match h {
                        mango_css::values::Length::Px(px) => px,
                        mango_css::values::Length::Percent(p) => pad_h * p / 100.0,
                        _ => img_h,
                    };
                    (width_px, height_px)
                }
            }
        };

        let target_w = draw_w.max(1.0);
        let target_h = draw_h.max(1.0);
        let resized = img.resize(target_w as u32, target_h as u32);

        let base_x = if bg_attachment == mango_css::values::BackgroundAttachment::Fixed {
            scroll_x
        } else {
            origin_rect.x()
        };
        let base_y = if bg_attachment == mango_css::values::BackgroundAttachment::Fixed {
            scroll_y
        } else {
            origin_rect.y()
        };

        let origin_x = match bg_position.0 {
            mango_css::values::Length::Auto => base_x,
            len => base_x + len.to_px_with_viewport(16.0, 16.0, pad_w - draw_w, pad_h - draw_h),
        };
        let origin_y = match bg_position.1 {
            mango_css::values::Length::Auto => base_y,
            len => base_y + len.to_px_with_viewport(16.0, 16.0, pad_h - draw_h, pad_h - draw_h),
        };

        match bg_repeat {
            mango_css::values::BackgroundRepeat::NoRepeat => {
                list.push(DisplayCommand::DrawImage {
                    x: origin_x,
                    y: origin_y,
                    width: target_w,
                    height: target_h,
                    src_width: resized.width,
                    src_height: resized.height,
                    pixels: std::sync::Arc::clone(&resized.pixels),
                });
            }
            mango_css::values::BackgroundRepeat::RepeatX => {
                list.push(DisplayCommand::PushClip { rect: target_rect });
                let mut start_x = origin_x;
                while start_x > target_rect.x() {
                    start_x -= target_w;
                }
                let mut cur_x = start_x;
                let max_x = target_rect.right();
                let mut count = 0;
                while cur_x < max_x && count < 64 {
                    list.push(DisplayCommand::DrawImage {
                        x: cur_x,
                        y: origin_y,
                        width: target_w,
                        height: target_h,
                        src_width: resized.width,
                        src_height: resized.height,
                        pixels: std::sync::Arc::clone(&resized.pixels),
                    });
                    cur_x += target_w;
                    count += 1;
                }
                list.push(DisplayCommand::PopClip);
            }
            mango_css::values::BackgroundRepeat::RepeatY => {
                list.push(DisplayCommand::PushClip { rect: target_rect });
                let mut start_y = origin_y;
                while start_y > target_rect.y() {
                    start_y -= target_h;
                }
                let mut cur_y = start_y;
                let max_y = target_rect.bottom();
                let mut count = 0;
                while cur_y < max_y && count < 64 {
                    list.push(DisplayCommand::DrawImage {
                        x: origin_x,
                        y: cur_y,
                        width: target_w,
                        height: target_h,
                        src_width: resized.width,
                        src_height: resized.height,
                        pixels: std::sync::Arc::clone(&resized.pixels),
                    });
                    cur_y += target_h;
                    count += 1;
                }
                list.push(DisplayCommand::PopClip);
            }
            mango_css::values::BackgroundRepeat::Repeat => {
                // Widen narrow horizontal strips (e.g. 1x50px tiles) in memory so tiling a
                // 400px+ box needs only a handful of DrawImage commands instead of hitting caps.
                let (tile_pixels, tile_w, tile_src_w) = if (1.0..32.0).contains(&target_w) {
                    let rw = resized.width as usize;
                    let rh = resized.height as usize;
                    let reps = (64usize / rw.max(1)).max(2);
                    let wide_w = rw * reps;
                    let mut tiled = Vec::with_capacity(wide_w * rh);
                    for row in 0..rh {
                        let row_slice = &resized.pixels[row * rw..(row + 1) * rw];
                        for _ in 0..reps {
                            tiled.extend_from_slice(row_slice);
                        }
                    }
                    (std::sync::Arc::from(tiled), wide_w as f32, wide_w as u32)
                } else {
                    (
                        std::sync::Arc::clone(&resized.pixels),
                        target_w,
                        resized.width,
                    )
                };
                list.push(DisplayCommand::PushClip { rect: target_rect });
                let mut start_y = origin_y;
                while start_y > target_rect.y() {
                    start_y -= target_h;
                }
                let mut start_x = origin_x;
                while start_x > target_rect.x() {
                    start_x -= tile_w;
                }
                let mut cur_y = start_y;
                let max_y = target_rect.bottom();
                let max_x = target_rect.right();
                let mut total_tiles = 0;
                while cur_y < max_y && total_tiles < 4096 {
                    let mut cur_x = start_x;
                    while cur_x < max_x && total_tiles < 4096 {
                        list.push(DisplayCommand::DrawImage {
                            x: cur_x,
                            y: cur_y,
                            width: tile_w,
                            height: target_h,
                            src_width: tile_src_w,
                            src_height: resized.height,
                            pixels: std::sync::Arc::clone(&tile_pixels),
                        });
                        cur_x += tile_w;
                        total_tiles += 1;
                    }
                    cur_y += target_h;
                }
                list.push(DisplayCommand::PopClip);
            }
        }
    }
    if blend {
        list.push(DisplayCommand::PopBlendMode);
    }
}

/// Paints background color and `background-clip: text` layers into a standalone command list
/// for compositing and masking through glyph bitmaps.
pub(crate) fn paint_background_for_clip_text(
    s: &ComputedStyle,
    rect: Rect,
    opacity: f32,
) -> Vec<DisplayCommand> {
    let mut cmds = Vec::new();
    let mut dl = DisplayList::new();
    let bg_color = apply_opacity(s.background_color, opacity);
    if bg_color.a > 0 && rect.width() > 0.0 && rect.height() > 0.0 {
        dl.push(DisplayCommand::FillRect {
            rect,
            color: bg_color,
        });
    }
    if !s.background_layers.is_empty() {
        for layer in s.background_layers.iter().rev() {
            if layer.clip != mango_css::values::BackgroundClip::Text
                && s.background_clip != mango_css::values::BackgroundClip::Text
            {
                continue;
            }
            let layer_blend = if layer.blend_mode != mango_css::values::BlendMode::Normal
                || !s.background_blend_modes().is_empty()
            {
                layer.blend_mode
            } else {
                s.background_blend_mode()
            };
            if let Some(gradient) = &layer.gradient {
                let blend = layer_blend != mango_css::values::BlendMode::Normal;
                if blend {
                    dl.push(DisplayCommand::PushBlendMode { mode: layer_blend });
                }
                let mut resolved_grad = (**gradient).clone();
                resolved_grad.resolve_current_color(s.color);
                dl.push(DisplayCommand::FillGradient {
                    rect,
                    gradient: Box::new(resolved_grad),
                    radii: [0.0; 4],
                    opacity,
                });
                if blend {
                    dl.push(DisplayCommand::PopBlendMode);
                }
            }
            if let Some(bg_url) = &layer.image {
                paint_background_image_layer(
                    bg_url,
                    rect,
                    rect,
                    layer.size,
                    layer.position,
                    layer.repeat,
                    layer.attachment,
                    layer_blend,
                    0.0,
                    0.0,
                    &mut dl,
                );
            }
        }
    } else {
        let blend_mode = s.background_blend_mode();
        let blend = blend_mode != mango_css::values::BlendMode::Normal;
        if let Some(gradient) = s.background_gradient() {
            if blend {
                dl.push(DisplayCommand::PushBlendMode { mode: blend_mode });
            }
            let mut resolved_grad = gradient.clone();
            resolved_grad.resolve_current_color(s.color);
            dl.push(DisplayCommand::FillGradient {
                rect,
                gradient: Box::new(resolved_grad),
                radii: [0.0; 4],
                opacity,
            });
            if blend {
                dl.push(DisplayCommand::PopBlendMode);
            }
        }
        if let Some(bg_url) = &s.background_image {
            paint_background_image_layer(
                bg_url,
                rect,
                rect,
                s.background_size,
                s.background_position,
                s.background_repeat,
                s.background_attachment,
                blend_mode,
                0.0,
                0.0,
                &mut dl,
            );
        }
    }
    cmds.extend(dl);
    cmds
}
