use mango_core::Rect;
use mango_css::computed::ComputedStyle;
use mango_paint::{DisplayCommand, DisplayList, FontStyle, FontWeight, TextDecoration};

use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;

use super::types::apply_opacity;

/// Resolved paint source established by an ancestor or box with `background-clip: text`.
#[derive(Debug, Clone)]
pub(crate) struct ClipTextPaint {
    pub(crate) solid_color: Option<mango_core::Color>,
    pub(crate) gradient: Option<Box<mango_css::values::Gradient>>,
    pub(crate) gradient_rect: Rect,
    pub(crate) bg_commands: Vec<DisplayCommand>,
}

/// Extracts a `ClipTextPaint` if `style` uses `background-clip: text` with a visible color, gradient, or image.
pub(crate) fn extract_clip_text_paint(
    style: &ComputedStyle,
    border_box: Rect,
    opacity: f32,
) -> Option<ClipTextPaint> {
    let has_clip_text_bg = style.background_clip == mango_css::values::BackgroundClip::Text;
    let has_clip_text_layer = style
        .background_layers
        .iter()
        .any(|l| l.clip == mango_css::values::BackgroundClip::Text);
    if !has_clip_text_bg && !has_clip_text_layer {
        return None;
    }

    let has_image = style.background_image.is_some()
        || style.background_layers.iter().any(|l| l.image.is_some());
    let has_multi_or_blend = style.background_layers.len() > 1
        || style.background_blend_mode() != mango_css::values::BlendMode::Normal
        || style
            .background_blend_modes()
            .iter()
            .any(|&m| m != mango_css::values::BlendMode::Normal)
        || style
            .background_layers
            .iter()
            .any(|l| l.blend_mode != mango_css::values::BlendMode::Normal);

    let has_solid_and_grad = has_clip_text_bg
        && style.background_color.a > 0
        && (style.background_gradient().is_some()
            || style.background_layers.iter().any(|l| {
                l.clip == mango_css::values::BackgroundClip::Text && l.gradient.is_some()
            }));

    if has_image || has_multi_or_blend || has_solid_and_grad {
        let paint_rect = Rect::new(
            border_box.x(),
            border_box.y(),
            border_box.width().max(1.0),
            border_box.height().max(1.0),
        );
        let bg_commands =
            super::background::paint_background_for_clip_text(style, paint_rect, opacity);
        if !bg_commands.is_empty() {
            return Some(ClipTextPaint {
                solid_color: None,
                gradient: None,
                gradient_rect: paint_rect,
                bg_commands,
            });
        }
    }

    let layer_grad = style.background_layers.iter().find_map(|l| {
        if l.clip == mango_css::values::BackgroundClip::Text {
            l.gradient.as_deref()
        } else {
            None
        }
    });
    let raw_grad = if has_clip_text_bg {
        layer_grad.or_else(|| style.background_gradient())
    } else {
        layer_grad
    };
    if !has_clip_text_bg && raw_grad.is_none() {
        return None;
    }

    let solid_color = if has_clip_text_bg && style.background_color.a > 0 {
        Some(apply_opacity(style.background_color, opacity))
    } else {
        None
    };
    let gradient = raw_grad.map(|g| {
        let mut resolved = g.clone();
        resolved.resolve_current_color(style.color);
        Box::new(resolved)
    });
    if solid_color.is_none() && gradient.is_none() {
        return None;
    }
    Some(ClipTextPaint {
        solid_color,
        gradient,
        gradient_rect: border_box,
        bg_commands: Vec::new(),
    })
}

fn push_draw_text_run(
    text: &mango_html::Atom,
    content_x: f32,
    content_y: f32,
    box_width: f32,
    color: mango_core::Color,
    s: &ComputedStyle,
    is_bold: bool,
    family: mango_paint::FontFamily,
    style_font: mango_paint::FontStyle,
    decoration: mango_paint::TextDecoration,
    list: &mut DisplayList,
) {
    let weight = if is_bold {
        FontWeight::Bold
    } else {
        FontWeight::Regular
    };
    if s.writing_mode == mango_css::values::WritingMode::VerticalRl
        || s.writing_mode == mango_css::values::WritingMode::VerticalLr
    {
        let glyph_advance = s.font_size;
        for (idx, ch) in text.chars().enumerate() {
            list.push(DisplayCommand::DrawText {
                text: ch.into(),
                x: content_x,
                y: content_y + idx as f32 * glyph_advance,
                color,
                font_size: s.font_size,
                weight,
                family,
                style: style_font,
                decoration,
                letter_spacing: 0.0,
            });
        }
    } else {
        list.push(DisplayCommand::DrawText {
            text: text.clone(),
            x: content_x,
            y: content_y,
            color,
            font_size: s.font_size,
            weight,
            family,
            style: style_font,
            decoration,
            letter_spacing: s.letter_spacing().to_px(s.font_size, 16.0, box_width),
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_text(
    box_node: &LayoutBox,
    style: Option<&ComputedStyle>,
    border_box: Rect,
    content_x: f32,
    content_y: f32,
    opacity: f32,
    clip_text: Option<&ClipTextPaint>,
    list: &mut DisplayList,
) {
    // 3. Paint Text (for text nodes)
    if let BoxType::TextNode(text) = &box_node.box_type
        && let Some(s) = style
        && !text.is_empty()
        && s.font_size > 0.5
        && (s.color.a > 0
            || clip_text.is_some()
            || s.background_clip == mango_css::values::BackgroundClip::Text
            || !s.text_decoration.is_none()
            || s.text_emphasis_style().mark_char().is_some()
            || !s.all_text_shadows().is_empty())
    {
        let is_bold = crate::inline_flow::is_bold_weight(s.font_weight, s.font_size);
        let family = mango_text::resolve_family(&s.font_family);
        let style_font = match s.font_style {
            mango_css::values::FontStyle::Italic => FontStyle::Italic,
            mango_css::values::FontStyle::Oblique => FontStyle::Oblique,
            mango_css::values::FontStyle::Normal => FontStyle::Normal,
        };
        let mut decoration = if s.text_decoration.has_underline() {
            TextDecoration::Underline
        } else if s.text_decoration.has_line_through() {
            TextDecoration::LineThrough
        } else if s.text_decoration.has_overline() {
            TextDecoration::Overline
        } else {
            TextDecoration::None
        };

        // Custom text-decoration rendering (custom thickness, color, or underline offset)
        let has_custom_decor = s.text_decoration_color().is_some()
            || s.text_underline_offset() != mango_css::values::Length::Auto
            || !matches!(
                s.text_decoration_thickness(),
                mango_css::values::TextDecorationThickness::Auto
                    | mango_css::values::TextDecorationThickness::FromFont
            );

        let text_w = box_node.dimensions.content.width();
        if text_w > 0.0 && !s.text_decoration.is_none() && has_custom_decor {
            let decor_color = apply_opacity(s.resolved_text_decoration_color(), opacity);
            let thickness_px = match s.text_decoration_thickness() {
                mango_css::values::TextDecorationThickness::Auto
                | mango_css::values::TextDecorationThickness::FromFont => {
                    (s.font_size / 14.0).max(1.0)
                }
                mango_css::values::TextDecorationThickness::Length(len) => {
                    len.to_px(s.font_size, 16.0, text_w).max(1.0)
                }
            };
            let fm = mango_text::font_manager();
            let font_weight = if is_bold {
                FontWeight::Bold
            } else {
                FontWeight::Regular
            };
            let font = fm.select_font(family, font_weight);
            let ascent = font
                .horizontal_line_metrics(s.font_size.max(1.0))
                .map(|lm| lm.ascent)
                .unwrap_or(s.font_size * 0.8);
            if s.text_decoration.has_underline() {
                let offset_px = s.text_underline_offset().to_px(s.font_size, 16.0, text_w);
                let line_y = (content_y + ascent + 2.0 + offset_px).round();
                list.push(DisplayCommand::DrawLine {
                    x1: content_x,
                    y1: line_y,
                    x2: content_x + text_w,
                    y2: line_y,
                    color: decor_color,
                    thickness: thickness_px,
                });
            }
            if s.text_decoration.has_overline() {
                let line_y = (content_y + 1.0).round();
                list.push(DisplayCommand::DrawLine {
                    x1: content_x,
                    y1: line_y,
                    x2: content_x + text_w,
                    y2: line_y,
                    color: decor_color,
                    thickness: thickness_px,
                });
            }
            if s.text_decoration.has_line_through() {
                let line_y = (content_y + ascent - (s.font_size * 0.3)).round();
                list.push(DisplayCommand::DrawLine {
                    x1: content_x,
                    y1: line_y,
                    x2: content_x + text_w,
                    y2: line_y,
                    color: decor_color,
                    thickness: thickness_px,
                });
            }
            // Suppress default decoration in DrawText so it is not drawn twice
            decoration = TextDecoration::None;
        }

        // Paint text-emphasis marks (e.g. ●, ○, •, etc.) above text glyphs
        if let Some(mark_char) = s.text_emphasis_style().mark_char() {
            let mark_text = mark_char.to_string();
            let emphasis_color = s.text_emphasis_color().unwrap_or(s.color);
            let mark_color = apply_opacity(emphasis_color, opacity);
            let mark_size = (s.font_size * 0.5).max(6.0);
            let mark_y = content_y - mark_size * 0.7;
            let char_count = text.chars().count();
            if char_count > 0 {
                let total_w = box_node.dimensions.content.width();
                let char_step = total_w / (char_count as f32);
                for (i, c) in text.chars().enumerate() {
                    if !c.is_whitespace() {
                        let char_x =
                            content_x + (i as f32 * char_step) + (char_step - mark_size) * 0.5;
                        list.push(DisplayCommand::DrawText {
                            text: mark_text.as_str().into(),
                            x: char_x,
                            y: mark_y,
                            color: mark_color,
                            font_size: mark_size,
                            weight: FontWeight::Regular,
                            family,
                            style: FontStyle::Normal,
                            decoration: TextDecoration::None,
                            letter_spacing: 0.0,
                        });
                    }
                }
            }
        }

        // Paint any text-shadow runs first so the glyphs sit on top.
        // Multiple shadows paint back-to-front (first shadow painted on top per CSS specs).
        for shadow in s.all_text_shadows().iter().rev() {
            if shadow.color.a > 0
                && (shadow.offset_x != 0.0 || shadow.offset_y != 0.0 || shadow.blur_radius > 0.0)
            {
                list.push(DisplayCommand::DrawTextShadow {
                    text: text.clone(),
                    x: content_x + shadow.offset_x,
                    y: content_y + shadow.offset_y,
                    color: apply_opacity(shadow.color, opacity),
                    font_size: s.font_size,
                    weight: if is_bold {
                        FontWeight::Bold
                    } else {
                        FontWeight::Regular
                    },
                    family,
                    style: style_font,
                    blur_radius: shadow.blur_radius,
                    letter_spacing: s.letter_spacing().to_px(
                        s.font_size,
                        16.0,
                        box_node.dimensions.content.width(),
                    ),
                });
            }
        }
        let own_clip = if clip_text.is_none() {
            extract_clip_text_paint(s, border_box, opacity)
        } else {
            None
        };
        let active_clip = clip_text.or(own_clip.as_ref());

        let fg_color = apply_opacity(s.color, opacity);
        if let Some(clip) = active_clip {
            if !clip.bg_commands.is_empty() {
                list.push(DisplayCommand::DrawTextClipped {
                    text: text.clone(),
                    x: content_x,
                    y: content_y,
                    bg_rect: clip.gradient_rect,
                    bg_commands: Box::new(clip.bg_commands.clone()),
                    fg_color,
                    font_size: s.font_size,
                    weight: if is_bold {
                        FontWeight::Bold
                    } else {
                        FontWeight::Regular
                    },
                    family,
                    style: style_font,
                    decoration,
                    letter_spacing: s.letter_spacing().to_px(
                        s.font_size,
                        16.0,
                        box_node.dimensions.content.width(),
                    ),
                });
                return;
            }
            if fg_color.a < 255 {
                if let Some(bg_color) = clip.solid_color {
                    push_draw_text_run(
                        text,
                        content_x,
                        content_y,
                        box_node.dimensions.content.width(),
                        bg_color,
                        s,
                        is_bold,
                        family,
                        style_font,
                        decoration,
                        list,
                    );
                }
            }
            if let Some(grad) = &clip.gradient {
                list.push(DisplayCommand::DrawTextWithGradient {
                    text: text.clone(),
                    x: content_x,
                    y: content_y,
                    gradient: grad.clone(),
                    gradient_rect: clip.gradient_rect,
                    font_size: s.font_size,
                    weight: if is_bold {
                        FontWeight::Bold
                    } else {
                        FontWeight::Regular
                    },
                    family,
                    style: style_font,
                    decoration,
                    letter_spacing: s.letter_spacing().to_px(
                        s.font_size,
                        16.0,
                        box_node.dimensions.content.width(),
                    ),
                });
            }
        }
        if fg_color.a > 0 {
            push_draw_text_run(
                text,
                content_x,
                content_y,
                box_node.dimensions.content.width(),
                fg_color,
                s,
                is_bold,
                family,
                style_font,
                decoration,
                list,
            );
        }
    }
}

/// Collects descendant text runs inside `box_node` for `background-clip: border-area text`.
pub(crate) fn collect_clip_text_runs(
    box_node: &LayoutBox,
    offset_x: f32,
    offset_y: f32,
    out: &mut Vec<mango_paint::ClipTextRun>,
) {
    for child in &box_node.children {
        if let BoxType::TextNode(text) = &child.box_type
            && !text.is_empty()
            && let Some(s) = &child.style
            && s.font_size > 0.5
        {
            let is_bold = crate::inline_flow::is_bold_weight(s.font_weight, s.font_size);
            let weight = if is_bold {
                FontWeight::Bold
            } else {
                FontWeight::Regular
            };
            let family = mango_text::resolve_family(&s.font_family);
            let style_font = match s.font_style {
                mango_css::values::FontStyle::Italic => FontStyle::Italic,
                mango_css::values::FontStyle::Oblique => FontStyle::Oblique,
                mango_css::values::FontStyle::Normal => FontStyle::Normal,
            };
            let letter_spacing =
                s.letter_spacing()
                    .to_px(s.font_size, 16.0, child.dimensions.content.width());
            out.push(mango_paint::ClipTextRun {
                text: text.clone(),
                x: child.dimensions.content.x() + offset_x,
                y: child.dimensions.content.y() + offset_y,
                font_size: s.font_size,
                weight,
                family,
                style: style_font,
                letter_spacing,
            });
        } else {
            collect_clip_text_runs(child, offset_x, offset_y, out);
        }
    }
}
