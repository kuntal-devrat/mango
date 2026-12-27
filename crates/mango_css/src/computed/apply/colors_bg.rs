//! Color, background, border color, shadow, mask, and filter properties.

use mango_core::Color;

use crate::computed::custom_props::is_current_color;
use crate::computed::style::ComputedStyle;
use crate::values::{
    BackgroundAttachment, BackgroundClip, BackgroundLayer, BackgroundOrigin, BackgroundRepeat,
    BackgroundSize, BorderImage, BoxShadow, BoxSizing, Length, MaskComposite, Value,
};

pub(crate) use super::bg_pos::{parse_position_axis, parse_position_val};

pub(crate) fn parse_background_size(val: &Value) -> Option<BackgroundSize> {
    match val {
        Value::BackgroundSize(s) => Some(*s),
        Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
            "auto" => Some(BackgroundSize::Auto),
            "cover" => Some(BackgroundSize::Cover),
            "contain" => Some(BackgroundSize::Contain),
            _ => None,
        },
        Value::Length(len) => Some(BackgroundSize::Explicit(*len, Length::Auto)),
        Value::Percentage(p) => Some(BackgroundSize::Explicit(Length::Percent(*p), Length::Auto)),
        Value::List(items) => {
            if items.is_empty() {
                return None;
            }
            if let Some(Value::List(sub)) = items.first() {
                return parse_background_size(&Value::List(sub.clone()));
            }
            let parse_dim = |v: &Value| match v {
                Value::Length(len) => Some(*len),
                Value::Percentage(p) => Some(Length::Percent(*p)),
                Value::Keyword(k) if k.eq_ignore_ascii_case("auto") => Some(Length::Auto),
                _ => None,
            };
            if items.len() == 1 {
                let w = parse_dim(&items[0])?;
                Some(BackgroundSize::Explicit(w, Length::Auto))
            } else {
                let w = parse_dim(&items[0])?;
                let h = parse_dim(&items[1])?;
                Some(BackgroundSize::Explicit(w, h))
            }
        }
        _ => None,
    }
}

pub(crate) fn apply_background_image(style: &mut ComputedStyle, val: &Value) {
    match val {
        Value::Url(url) => {
            style.background_image = Some(url.clone());
            style.background_layers = vec![BackgroundLayer {
                image: Some(url.clone()),
                repeat: style.background_repeat,
                size: style.background_size,
                position: style.background_position,
                attachment: style.background_attachment,
                origin: style.background_origin,
                clip: style.background_clip,
                ..Default::default()
            }];
        }
        Value::String(url) => {
            style.background_image = Some(url.clone());
            style.background_layers = vec![BackgroundLayer {
                image: Some(url.clone()),
                repeat: style.background_repeat,
                size: style.background_size,
                position: style.background_position,
                attachment: style.background_attachment,
                origin: style.background_origin,
                clip: style.background_clip,
                ..Default::default()
            }];
        }
        Value::Gradient(g) => {
            let mut grad = (**g).clone();
            grad.resolve_current_color(style.color);
            grad.resolve_var_colors(&style.custom_properties);
            style.rare_box_mut().background_gradient = Some(grad.clone());
            style.background_layers = vec![BackgroundLayer {
                gradient: Some(Box::new(grad)),
                repeat: style.background_repeat,
                size: style.background_size,
                position: style.background_position,
                attachment: style.background_attachment,
                origin: style.background_origin,
                clip: style.background_clip,
                ..Default::default()
            }];
        }
        Value::List(items) => {
            let saved_blends = style.background_blend_modes().to_vec();
            let fallback_blend = style.background_blend_mode();
            let mut layers = Vec::new();
            for (idx, it) in items.iter().enumerate() {
                let blend_mode = if !saved_blends.is_empty() {
                    saved_blends[idx % saved_blends.len()]
                } else {
                    fallback_blend
                };
                let mut layer = BackgroundLayer {
                    repeat: style.background_repeat,
                    size: style.background_size,
                    position: style.background_position,
                    attachment: style.background_attachment,
                    origin: style.background_origin,
                    clip: style.background_clip,
                    blend_mode,
                    ..Default::default()
                };
                match it {
                    Value::Url(u) | Value::String(u) => layer.image = Some(u.clone()),
                    Value::Gradient(g) => {
                        let mut grad = (**g).clone();
                        grad.resolve_current_color(style.color);
                        grad.resolve_var_colors(&style.custom_properties);
                        layer.gradient = Some(Box::new(grad));
                    }
                    _ => {}
                }
                layers.push(layer);
            }
            if let Some(first) = layers.first() {
                style.background_image = first.image.clone();
                style.rare_box_mut().background_gradient =
                    first.gradient.as_ref().map(|g| (**g).clone());
            }
            style.background_layers = layers;
        }
        Value::Keyword(k) if k.eq_ignore_ascii_case("none") => {
            style.background_image = None;
            if let Some(rare) = &mut style.rare_box {
                let b = std::sync::Arc::make_mut(rare);
                b.background_gradient = None;
            }
            style.background_layers.clear();
        }
        _ => {}
    }
}

pub(crate) fn parse_box_shadow_from_values(items: &[Value]) -> Option<BoxShadow> {
    let mut offset_x = None;
    let mut offset_y = None;
    let mut blur_radius = 0.0f32;
    let mut spread_radius = 0.0f32;
    let mut color = Color::rgba(0, 0, 0, 255);
    let mut inset = false;
    let mut len_count = 0;

    for item in items {
        match item {
            Value::Keyword(k) if k.eq_ignore_ascii_case("inset") => inset = true,
            Value::Length(len) => {
                let px = match len {
                    Length::Px(p) => *p,
                    Length::Em(e) => *e * 16.0,
                    Length::Rem(r) => *r * 16.0,
                    Length::Calc(c) => c.px,
                    _ => 0.0,
                };
                match len_count {
                    0 => offset_x = Some(px),
                    1 => offset_y = Some(px),
                    2 => blur_radius = px,
                    3 => spread_radius = px,
                    _ => {}
                }
                len_count += 1;
            }
            Value::Number(n) => {
                let px = *n;
                match len_count {
                    0 => offset_x = Some(px),
                    1 => offset_y = Some(px),
                    2 => blur_radius = px,
                    3 => spread_radius = px,
                    _ => {}
                }
                len_count += 1;
            }
            Value::Color(c) => color = *c,
            Value::Var { fallback, .. } => {
                if let Some(fb) = fallback
                    && let Value::Color(c) = &**fb
                {
                    color = *c;
                }
            }
            _ => {}
        }
    }

    if let (Some(ox), Some(oy)) = (offset_x, offset_y) {
        Some(BoxShadow {
            offset_x: ox,
            offset_y: oy,
            blur_radius,
            spread_radius,
            color,
            inset,
        })
    } else {
        None
    }
}

fn resolve_dynamic_color_str(s: &str, current_color: Color, font_size: f32) -> Option<Color> {
    if let Some(c) = Value::parse_color(s) {
        return Some(c);
    }
    let mut resolved = s.to_string();
    if resolved.contains("currentColor") || resolved.contains("currentcolor") {
        let cur_str = crate::values::color::format_color_css(&current_color);
        resolved = resolved
            .replace("currentColor", &cur_str)
            .replace("currentcolor", &cur_str);
    }
    if resolved.contains("em") {
        let mut out = String::with_capacity(resolved.len());
        let mut rest = resolved.as_str();
        while let Some(idx) = rest.find("em") {
            let before = &rest[..idx];
            let num_start = before
                .rfind(|c: char| !c.is_numeric() && c != '.' && c != '-')
                .map(|i| i + 1)
                .unwrap_or(0);
            if let Ok(num) = before[num_start..].parse::<f32>() {
                out.push_str(&before[..num_start]);
                out.push_str(&format!("{:.4}px", num * font_size));
                rest = &rest[idx + 2..];
            } else {
                out.push_str(&rest[..idx + 2]);
                rest = &rest[idx + 2..];
            }
        }
        out.push_str(rest);
        resolved = out;
    }
    Value::parse_color(&resolved)
}

/// Pre-applies early color so `currentColor` resolves accurately for subsequent properties.
pub(crate) fn pre_apply_color(
    style: &mut ComputedStyle,
    resolved_cascaded: &impl crate::cascade::CascadePropertyMap,
    parent_style: Option<&ComputedStyle>,
) {
    if let Some(val) = resolved_cascaded.get_property("color") {
        if super::css_wide::apply_css_wide_keyword(style, "color", val, parent_style) {
            return;
        }
        if let Value::Color(c) = val {
            style.color = *c;
        } else if let Value::Keyword(s) | Value::String(s) = val {
            let cur = parent_style.map(|p| p.color).unwrap_or(style.color);
            if let Some(c) = resolve_dynamic_color_str(s, cur, style.font_size) {
                style.color = c;
            }
        } else if is_current_color(val)
            && let Some(p) = parent_style
        {
            style.color = p.color;
        }
    }
}

/// Pre-applies background base defaults & background-image deterministically.
pub(crate) fn pre_apply_background_defaults(
    style: &mut ComputedStyle,
    resolved_cascaded: &impl crate::cascade::CascadePropertyMap,
) {
    if let Some(val) = resolved_cascaded.get_property("background-repeat") {
        match val {
            Value::BackgroundRepeat(r) => style.background_repeat = *r,
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "repeat" => style.background_repeat = BackgroundRepeat::Repeat,
                "repeat-x" => style.background_repeat = BackgroundRepeat::RepeatX,
                "repeat-y" => style.background_repeat = BackgroundRepeat::RepeatY,
                "no-repeat" => style.background_repeat = BackgroundRepeat::NoRepeat,
                _ => {}
            },
            _ => {}
        }
    }
    if let Some(val) = resolved_cascaded.get_property("background-attachment") {
        match val {
            Value::BackgroundAttachment(a) => style.background_attachment = *a,
            Value::Keyword(k) => {
                if let Some(a) = BackgroundAttachment::parse(k) {
                    style.background_attachment = a;
                }
            }
            _ => {}
        }
    }
    if let Some(val) = resolved_cascaded.get_property("background-clip") {
        match val {
            Value::BackgroundClip(c) => style.background_clip = *c,
            Value::Keyword(k) => {
                if let Some(c) = BackgroundClip::parse(k) {
                    style.background_clip = c;
                }
            }
            Value::BoxSizing(bs) => match bs {
                BoxSizing::BorderBox => style.background_clip = BackgroundClip::BorderBox,
                BoxSizing::ContentBox => style.background_clip = BackgroundClip::ContentBox,
            },
            _ => {}
        }
    }
    if let Some(val) = resolved_cascaded
        .get_property("background-origin")
        .or_else(|| resolved_cascaded.get_property("-webkit-background-origin"))
    {
        match val {
            Value::BackgroundOrigin(o) => style.background_origin = *o,
            Value::Keyword(k) => {
                if let Some(o) = BackgroundOrigin::parse(k) {
                    style.background_origin = o;
                }
            }
            Value::BoxSizing(bs) => match bs {
                BoxSizing::BorderBox => style.background_origin = BackgroundOrigin::BorderBox,
                BoxSizing::ContentBox => style.background_origin = BackgroundOrigin::ContentBox,
            },
            _ => {}
        }
    }
    if let Some(pos) = resolved_cascaded
        .get_property("background-position")
        .and_then(parse_position_val)
    {
        style.background_position = pos;
    }
    if let Some(px) = resolved_cascaded
        .get_property("background-position-x")
        .and_then(|v| parse_position_axis(v, false))
    {
        style.background_position.0 = px;
    }
    if let Some(py) = resolved_cascaded
        .get_property("background-position-y")
        .and_then(|v| parse_position_axis(v, true))
    {
        style.background_position.1 = py;
    }
    if let Some(s) = resolved_cascaded
        .get_property("background-size")
        .and_then(parse_background_size)
    {
        style.background_size = s;
    }
    if let Some(val) = resolved_cascaded.get_property("background-image") {
        apply_background_image(style, val);
    }
}

/// Applies color, background, border-color, shadow, mask, and filter properties.
pub(crate) fn apply_colors_bg_property(
    style: &mut ComputedStyle,
    prop: &str,
    val: &Value,
    parent_style: Option<&ComputedStyle>,
) -> bool {
    match prop {
        "color" => {
            if let Value::Color(c) = val {
                style.color = *c;
            } else if let Value::Keyword(s) | Value::String(s) = val {
                let cur = parent_style.map(|p| p.color).unwrap_or(style.color);
                if let Some(c) = resolve_dynamic_color_str(s, cur, style.font_size) {
                    style.color = c;
                }
            } else if is_current_color(val)
                && let Some(p) = parent_style
            {
                style.color = p.color;
            }
        }
        "background-color" => {
            if let Value::Color(c) = val {
                style.background_color = *c;
            } else if let Value::Keyword(s) | Value::String(s) = val {
                if let Some(c) = resolve_dynamic_color_str(s, style.color, style.font_size) {
                    style.background_color = c;
                }
            } else if is_current_color(val) {
                style.background_color = style.color;
            }
        }
        "fill" => {
            if let Value::Color(c) = val {
                style.fill = Some(*c);
            } else if let Value::Keyword(s) | Value::String(s) = val {
                if s.eq_ignore_ascii_case("none") {
                    style.fill = None;
                } else if let Some(c) = resolve_dynamic_color_str(s, style.color, style.font_size) {
                    style.fill = Some(c);
                }
            } else if is_current_color(val) {
                style.fill = Some(style.color);
            }
        }
        "stroke" => {
            if let Value::Color(c) = val {
                style.stroke = Some(*c);
            } else if let Value::Keyword(s) | Value::String(s) = val {
                if s.eq_ignore_ascii_case("none") {
                    style.stroke = None;
                } else if let Some(c) = resolve_dynamic_color_str(s, style.color, style.font_size) {
                    style.stroke = Some(c);
                }
            } else if is_current_color(val) {
                style.stroke = Some(style.color);
            }
        }
        "background-image" => {}
        "background-gradient" => match val {
            Value::Gradient(g) => {
                let mut grad = (**g).clone();
                grad.resolve_current_color(style.color);
                grad.resolve_var_colors(&style.custom_properties);
                style.rare_box_mut().background_gradient = Some(grad);
            }
            Value::Keyword(k) if k.eq_ignore_ascii_case("none") => {
                if let Some(rare) = &mut style.rare_box {
                    std::sync::Arc::make_mut(rare).background_gradient = None;
                }
            }
            _ => {}
        },
        "background-repeat" => match val {
            Value::BackgroundRepeat(r) => {
                style.background_repeat = *r;
                for layer in &mut style.background_layers {
                    layer.repeat = *r;
                }
            }
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "repeat" => {
                    style.background_repeat = BackgroundRepeat::Repeat;
                    for layer in &mut style.background_layers {
                        layer.repeat = BackgroundRepeat::Repeat;
                    }
                }
                "repeat-x" => {
                    style.background_repeat = BackgroundRepeat::RepeatX;
                    for layer in &mut style.background_layers {
                        layer.repeat = BackgroundRepeat::RepeatX;
                    }
                }
                "repeat-y" => {
                    style.background_repeat = BackgroundRepeat::RepeatY;
                    for layer in &mut style.background_layers {
                        layer.repeat = BackgroundRepeat::RepeatY;
                    }
                }
                "no-repeat" => {
                    style.background_repeat = BackgroundRepeat::NoRepeat;
                    for layer in &mut style.background_layers {
                        layer.repeat = BackgroundRepeat::NoRepeat;
                    }
                }
                _ => {}
            },
            Value::List(items) => {
                let layers = &mut style.background_layers;
                for (i, it) in items.iter().enumerate() {
                    let rep = match it {
                        Value::BackgroundRepeat(r) => Some(*r),
                        Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                            "repeat" => Some(BackgroundRepeat::Repeat),
                            "repeat-x" => Some(BackgroundRepeat::RepeatX),
                            "repeat-y" => Some(BackgroundRepeat::RepeatY),
                            "no-repeat" => Some(BackgroundRepeat::NoRepeat),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(r) = rep
                        && i < layers.len()
                    {
                        layers[i].repeat = r;
                    }
                }
            }
            _ => {}
        },
        "background-size" => {
            if let Some(s) = parse_background_size(val) {
                style.background_size = s;
                for layer in &mut style.background_layers {
                    layer.size = s;
                }
            }
        }
        "background-position" => {
            if let Some(pos) = parse_position_val(val) {
                style.background_position = pos;
                for layer in &mut style.background_layers {
                    layer.position = pos;
                }
            }
        }
        "background-position-x" => {
            if let Some(px) = parse_position_axis(val, false) {
                style.background_position.0 = px;
                for layer in &mut style.background_layers {
                    layer.position.0 = px;
                }
            }
        }
        "background-position-y" => {
            if let Some(py) = parse_position_axis(val, true) {
                style.background_position.1 = py;
                for layer in &mut style.background_layers {
                    layer.position.1 = py;
                }
            }
        }
        "background-attachment" => match val {
            Value::BackgroundAttachment(a) => {
                style.background_attachment = *a;
                for layer in &mut style.background_layers {
                    layer.attachment = *a;
                }
            }
            Value::Keyword(k) => {
                if let Some(a) = BackgroundAttachment::parse(k) {
                    style.background_attachment = a;
                    for layer in &mut style.background_layers {
                        layer.attachment = a;
                    }
                }
            }
            Value::List(items) => {
                let layers = &mut style.background_layers;
                for (i, it) in items.iter().enumerate() {
                    let att = match it {
                        Value::BackgroundAttachment(a) => Some(*a),
                        Value::Keyword(k) => BackgroundAttachment::parse(k),
                        _ => None,
                    };
                    if let Some(a) = att
                        && i < layers.len()
                    {
                        layers[i].attachment = a;
                    }
                }
                if let Some(first) = layers.first() {
                    style.background_attachment = first.attachment;
                }
            }
            _ => {}
        },
        "background-clip" | "-webkit-background-clip" => match val {
            Value::BackgroundClip(c) => {
                style.background_clip = *c;
                for layer in &mut style.background_layers {
                    layer.clip = *c;
                }
            }
            Value::Keyword(k) => {
                if let Some(c) = BackgroundClip::parse(k) {
                    style.background_clip = c;
                    for layer in &mut style.background_layers {
                        layer.clip = c;
                    }
                }
            }
            Value::BoxSizing(bs) => {
                let c = match bs {
                    BoxSizing::BorderBox => BackgroundClip::BorderBox,
                    BoxSizing::ContentBox => BackgroundClip::ContentBox,
                };
                style.background_clip = c;
                for layer in &mut style.background_layers {
                    layer.clip = c;
                }
            }
            Value::List(items) => {
                let parsed: Vec<BackgroundClip> = items
                    .iter()
                    .filter_map(|it| match it {
                        Value::BackgroundClip(c) => Some(*c),
                        Value::Keyword(k) => BackgroundClip::parse(k),
                        Value::BoxSizing(BoxSizing::BorderBox) => Some(BackgroundClip::BorderBox),
                        Value::BoxSizing(BoxSizing::ContentBox) => Some(BackgroundClip::ContentBox),
                        _ => None,
                    })
                    .collect();
                if !parsed.is_empty() {
                    let layers = &mut style.background_layers;
                    for (i, layer) in layers.iter_mut().enumerate() {
                        layer.clip = parsed[i % parsed.len()];
                    }
                    let color_idx = layers.len().saturating_sub(1) % parsed.len();
                    style.background_clip = parsed[color_idx];
                }
            }
            _ => {}
        },
        "background-origin" | "-webkit-background-origin" => match val {
            Value::BackgroundOrigin(o) => {
                style.background_origin = *o;
                for layer in &mut style.background_layers {
                    layer.origin = *o;
                }
            }
            Value::Keyword(k) => {
                if let Some(o) = BackgroundOrigin::parse(k) {
                    style.background_origin = o;
                    for layer in &mut style.background_layers {
                        layer.origin = o;
                    }
                }
            }
            Value::BoxSizing(bs) => {
                let o = match bs {
                    BoxSizing::BorderBox => BackgroundOrigin::BorderBox,
                    BoxSizing::ContentBox => BackgroundOrigin::ContentBox,
                };
                style.background_origin = o;
                for layer in &mut style.background_layers {
                    layer.origin = o;
                }
            }
            Value::List(items) => {
                let layers = &mut style.background_layers;
                for (i, it) in items.iter().enumerate() {
                    let orig = match it {
                        Value::BackgroundOrigin(o) => Some(*o),
                        Value::Keyword(k) => BackgroundOrigin::parse(k),
                        Value::BoxSizing(BoxSizing::BorderBox) => Some(BackgroundOrigin::BorderBox),
                        Value::BoxSizing(BoxSizing::ContentBox) => {
                            Some(BackgroundOrigin::ContentBox)
                        }
                        _ => None,
                    };
                    if let Some(o) = orig
                        && i < layers.len()
                    {
                        layers[i].origin = o;
                    }
                }
                if let Some(first) = layers.first() {
                    style.background_origin = first.origin;
                }
            }
            _ => {}
        },
        "border-image" => {
            if let Value::BorderImage(bi) = val {
                style.border_image = Some((**bi).clone())
            }
        }
        "border-image-source" => match val {
            Value::Url(url) => {
                let bi = style.border_image.get_or_insert_with(BorderImage::default);
                bi.source = Some(url.clone());
                bi.gradient = None;
            }
            Value::Gradient(g) => {
                let bi = style.border_image.get_or_insert_with(BorderImage::default);
                bi.gradient = Some(g.clone());
                bi.source = None;
            }
            Value::Keyword(k) if k.eq_ignore_ascii_case("none") => {
                if let Some(bi) = &mut style.border_image {
                    bi.source = None;
                    bi.gradient = None;
                }
            }
            _ => {}
        },
        "mask-composite" | "-webkit-mask-composite" => match val {
            Value::MaskComposite(mc) => style.rare_box_mut().mask_composite = *mc,
            Value::Keyword(k) => {
                if let Some(mc) = MaskComposite::parse(k) {
                    style.rare_box_mut().mask_composite = mc;
                }
            }
            _ => {}
        },
        "mask-image" | "-webkit-mask-image" => match val {
            Value::Url(url) => style.rare_box_mut().mask_image = Some(url.clone()),
            Value::String(url) => style.rare_box_mut().mask_image = Some(url.clone()),
            Value::Keyword(k) if k.eq_ignore_ascii_case("none") => {
                if let Some(rare) = &mut style.rare_box {
                    std::sync::Arc::make_mut(rare).mask_image = None;
                }
            }
            _ => {}
        },
        "mask-size" | "-webkit-mask-size" => match val {
            Value::BackgroundSize(s) => style.rare_box_mut().mask_size = Some(*s),
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "auto" => style.rare_box_mut().mask_size = Some(BackgroundSize::Auto),
                "cover" => style.rare_box_mut().mask_size = Some(BackgroundSize::Cover),
                "contain" => style.rare_box_mut().mask_size = Some(BackgroundSize::Contain),
                _ => {}
            },
            Value::Length(len) => {
                style.rare_box_mut().mask_size = Some(BackgroundSize::Explicit(*len, Length::Auto))
            }
            Value::List(items) if items.len() >= 2 => {
                let w = match &items[0] {
                    Value::Length(len) => *len,
                    _ => Length::Auto,
                };
                let h = match &items[1] {
                    Value::Length(len) => *len,
                    _ => Length::Auto,
                };
                style.rare_box_mut().mask_size = Some(BackgroundSize::Explicit(w, h));
            }
            _ => {}
        },
        "mask-repeat" | "-webkit-mask-repeat" => match val {
            Value::BackgroundRepeat(r) => style.rare_box_mut().mask_repeat = Some(*r),
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "repeat" => style.rare_box_mut().mask_repeat = Some(BackgroundRepeat::Repeat),
                "repeat-x" => style.rare_box_mut().mask_repeat = Some(BackgroundRepeat::RepeatX),
                "repeat-y" => style.rare_box_mut().mask_repeat = Some(BackgroundRepeat::RepeatY),
                "no-repeat" => style.rare_box_mut().mask_repeat = Some(BackgroundRepeat::NoRepeat),
                _ => {}
            },
            _ => {}
        },
        "mask-position" | "-webkit-mask-position" => {
            if let Some(pos) = parse_position_val(val) {
                style.rare_box_mut().mask_position = Some(pos);
            }
        }
        "mask-mode" | "-webkit-mask-mode" => match val {
            Value::MaskMode(mm) => style.rare_box_mut().mask_mode = *mm,
            Value::Keyword(k) => {
                if let Some(mm) = crate::values::MaskMode::parse(k) {
                    style.rare_box_mut().mask_mode = mm;
                }
            }
            _ => {}
        },

        // Border colors
        "border-top-color" => {
            if let Value::Color(c) = val {
                style.border_top_color = *c;
            } else if let Value::Keyword(s) | Value::String(s) = val {
                if let Some(c) = resolve_dynamic_color_str(s, style.color, style.font_size) {
                    style.border_top_color = c;
                }
            } else if is_current_color(val) {
                style.border_top_color = style.color;
            }
        }
        "border-right-color" => {
            if let Value::Color(c) = val {
                style.border_right_color = *c;
            } else if let Value::Keyword(s) | Value::String(s) = val {
                if let Some(c) = resolve_dynamic_color_str(s, style.color, style.font_size) {
                    style.border_right_color = c;
                }
            } else if is_current_color(val) {
                style.border_right_color = style.color;
            }
        }
        "border-bottom-color" => {
            if let Value::Color(c) = val {
                style.border_bottom_color = *c;
            } else if let Value::Keyword(s) | Value::String(s) = val {
                if let Some(c) = resolve_dynamic_color_str(s, style.color, style.font_size) {
                    style.border_bottom_color = c;
                }
            } else if is_current_color(val) {
                style.border_bottom_color = style.color;
            }
        }
        "border-left-color" => {
            if let Value::Color(c) = val {
                style.border_left_color = *c;
            } else if let Value::Keyword(s) | Value::String(s) = val {
                if let Some(c) = resolve_dynamic_color_str(s, style.color, style.font_size) {
                    style.border_left_color = c;
                }
            } else if is_current_color(val) {
                style.border_left_color = style.color;
            }
        }

        "box-shadow" => match val {
            Value::BoxShadow(bs) => {
                let rare = style.rare_box_mut();
                rare.box_shadow = Some(*bs);
                rare.box_shadows = vec![*bs];
            }
            Value::List(items) => {
                let mut shadows = Vec::new();
                for item in items {
                    if let Value::BoxShadow(bs) = item {
                        shadows.push(*bs);
                    }
                }
                if !shadows.is_empty() {
                    let rare = style.rare_box_mut();
                    rare.box_shadow = shadows.first().copied();
                    rare.box_shadows = shadows;
                } else if let Some(bs) = parse_box_shadow_from_values(items) {
                    let rare = style.rare_box_mut();
                    rare.box_shadow = Some(bs);
                    rare.box_shadows = vec![bs];
                }
            }
            Value::Keyword(k) if k.eq_ignore_ascii_case("none") => {
                if let Some(rare) = &mut style.rare_box {
                    let b = std::sync::Arc::make_mut(rare);
                    b.box_shadow = None;
                    b.box_shadows.clear();
                }
            }
            _ => {}
        },
        "filter" | "-webkit-filter" => match val {
            Value::Filter(fns) => style.rare_box_mut().filter = fns.clone(),
            Value::Keyword(k) if k.eq_ignore_ascii_case("none") => {
                if let Some(rare) = &mut style.rare_box {
                    std::sync::Arc::make_mut(rare).filter.clear();
                }
            }
            _ => {}
        },
        "backdrop-filter" | "-webkit-backdrop-filter" => match val {
            Value::Filter(fns) => style.rare_box_mut().backdrop_filter = fns.clone(),
            Value::Keyword(k) if k.eq_ignore_ascii_case("none") => {
                if let Some(rare) = &mut style.rare_box {
                    std::sync::Arc::make_mut(rare).backdrop_filter.clear();
                }
            }
            _ => {}
        },
        "mix-blend-mode" => match val {
            Value::BlendMode(bm) => style.rare_box_mut().mix_blend_mode = *bm,
            Value::Keyword(k) => {
                if let Some(bm) = crate::values::BlendMode::parse(k) {
                    style.rare_box_mut().mix_blend_mode = bm;
                }
            }
            _ => {}
        },
        "background-blend-mode" => {
            let mut modes = Vec::new();
            match val {
                Value::BlendMode(bm) => modes.push(*bm),
                Value::Keyword(k) => {
                    if let Some(bm) = crate::values::BlendMode::parse(k) {
                        modes.push(bm);
                    }
                }
                Value::List(items) => {
                    for it in items {
                        match it {
                            Value::BlendMode(bm) => modes.push(*bm),
                            Value::Keyword(k) => {
                                if let Some(bm) = crate::values::BlendMode::parse(k) {
                                    modes.push(bm);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            if let Some(&first) = modes.first() {
                let rare = style.rare_box_mut();
                rare.background_blend_mode = first;
                rare.background_blend_modes = modes.clone();
                for (i, layer) in style.background_layers.iter_mut().enumerate() {
                    layer.blend_mode = modes[i % modes.len()];
                }
            }
        }
        "clip" => match val {
            Value::Clip(cr) => style.rare_box_mut().clip = *cr,
            Value::Keyword(k) if k.eq_ignore_ascii_case("auto") => {
                if let Some(rare) = &mut style.rare_box {
                    std::sync::Arc::make_mut(rare).clip = crate::values::ClipRect::Auto;
                }
            }
            _ => {}
        },

        "clip-path" | "-webkit-clip-path" => match val {
            Value::ClipPath(cp) => {
                let rare = style.rare_box_mut();
                rare.clip_path = cp.clone();
                rare.clip_path_box = crate::values::GeometryBox::BorderBox;
            }
            Value::List(items) if items.len() == 2 => {
                if let (Value::ClipPath(cp), Value::Keyword(gb_str)) = (&items[0], &items[1]) {
                    let rare = style.rare_box_mut();
                    rare.clip_path = cp.clone();
                    rare.clip_path_box = crate::values::GeometryBox::parse(gb_str)
                        .unwrap_or(crate::values::GeometryBox::BorderBox);
                }
            }
            Value::Keyword(k) if k.eq_ignore_ascii_case("none") => {
                if let Some(rare) = &mut style.rare_box {
                    let b = std::sync::Arc::make_mut(rare);
                    b.clip_path = crate::values::ClipPath::None;
                    b.clip_path_box = crate::values::GeometryBox::BorderBox;
                }
            }
            _ => {}
        },

        "outline-color" => match val {
            Value::Color(c) => style.rare_layout_mut().outline_color = *c,
            Value::CurrentColor => style.rare_layout_mut().outline_color = style.color,
            Value::Keyword(k) => {
                if k.eq_ignore_ascii_case("invert") {
                    style.rare_layout_mut().outline_color = Color::BLACK;
                } else if let Some(c) = Value::parse_color(k) {
                    style.rare_layout_mut().outline_color = c;
                }
            }
            _ => {}
        },
        _ => return false,
    }
    true
}
