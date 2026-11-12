use std::collections::HashMap;

use mango_css::values::Length;

use crate::box_model::BoxType;
use crate::style_tree::StyledNode;

use super::types::{LayoutBox, MapArea, get_image_map, parse_dimension_attr};

pub(crate) fn resolve_map_areas(
    usemap: &str,
    maps: Option<&HashMap<String, Vec<MapArea>>>,
) -> Option<Vec<MapArea>> {
    let clean_name = usemap.trim().trim_start_matches('#').to_ascii_lowercase();
    if let Some(m) = maps
        && let Some(areas) = m.get(&clean_name)
    {
        return Some(areas.clone());
    }
    get_image_map(usemap)
}

/// Splits a `srcset` attribute into candidates without incorrectly splitting on commas inside `data:` URIs.
pub fn parse_srcset_candidates(srcset: &str) -> Vec<&str> {
    let mut list = Vec::new();
    let s = srcset.trim();
    if s.is_empty() {
        return list;
    }
    let mut start = 0;
    let mut in_data_header = false;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if s[i..].starts_with("data:") {
            in_data_header = true;
        }
        if bytes[i] == b',' {
            if in_data_header {
                in_data_header = false;
            } else {
                let candidate = s[start..i].trim();
                if !candidate.is_empty() {
                    list.push(candidate);
                }
                start = i + 1;
            }
        }
        i += 1;
    }
    let tail = s[start..].trim();
    if !tail.is_empty() {
        list.push(tail);
    }
    list
}

/// Builds a [`ReplacedElement`](BoxType::ReplacedElement) for `<img>` elements.
///
/// Reads `src`, `width`, and `height` attributes. Supports `data:` URIs for inline images.
#[allow(dead_code)]
pub fn build_replaced_element(styled_node: &StyledNode) -> LayoutBox {
    build_replaced_element_with_maps(styled_node, None)
}

pub fn build_replaced_element_with_maps(
    styled_node: &StyledNode,
    maps: Option<&HashMap<String, Vec<MapArea>>>,
) -> LayoutBox {
    let get_attr = |name: &str| -> Option<&str> {
        styled_node
            .attributes
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };

    // Parse explicit width/height: prefer CSS style if px, otherwise HTML attributes
    let explicit_w: Option<f32> = match styled_node.style.width {
        Length::Px(px) if px > 0.0 => Some(px),
        _ => get_attr("width").and_then(parse_dimension_attr),
    };
    let explicit_h: Option<f32> = match styled_node.style.height {
        Length::Px(px) if px > 0.0 => Some(px),
        _ => get_attr("height").and_then(parse_dimension_attr),
    };

    // Helper to try decoding data URI or getting from cache (including with https: prefix)
    let lookup_image = |url: &str| -> Option<mango_render::image_decode::DecodedImage> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(img) = mango_render::image_decode::decode_data_uri(trimmed) {
            return Some(img);
        }
        if let Some(img) = mango_render::image_decode::get_cached_image(trimmed) {
            return Some(img);
        }
        if trimmed.starts_with("//") {
            let https_url = format!("https:{trimmed}");
            if let Some(img) = mango_render::image_decode::get_cached_image(&https_url) {
                return Some(img);
            }
        }
        None
    };

    // 1. First priority: check <picture> / <source> responsive image candidates
    let mut decoded = None;
    if let Some(pic_sources) = get_attr("_mango_picture_sources") {
        let (vp_w, vp_h) = mango_css::get_current_viewport();
        let (vp_w, vp_h) = if vp_w > 0.0 && vp_h > 0.0 {
            (vp_w, vp_h)
        } else {
            (800.0, 600.0)
        };

        for line in pic_sources.lines() {
            let mut parts = line.split('\t');
            let srcset = parts.next().unwrap_or("");
            let media = parts.next().unwrap_or("");
            let mime = parts.next().unwrap_or("");

            // Check media query against active viewport
            if !media.is_empty() && !mango_css::matches_media_query_size(media, vp_w, vp_h) {
                continue;
            }
            // Check MIME type
            if !mime.is_empty() {
                let lower_mime = mime.to_ascii_lowercase();
                if !lower_mime.starts_with("image/") {
                    continue;
                }
            }
            // Candidate matched! Try each candidate in srcset
            for candidate in parse_srcset_candidates(srcset) {
                let url = candidate.split_whitespace().next().unwrap_or("");
                if let Some(img) = lookup_image(url) {
                    decoded = Some(img);
                    break;
                }
            }
            if decoded.is_some() {
                break;
            }
        }
    }

    let src = get_attr("src").unwrap_or("");
    let mut no_aspect_ratio = false;
    if src.starts_with("data:image/svg+xml") || src.ends_with(".svg") || src.contains(".svg?") {
        let svg_str: Option<String> = if let Some(rest) = src.strip_prefix("data:image/svg+xml") {
            let data = rest
                .strip_prefix(',')
                .or_else(|| rest.strip_prefix(";utf8,"))
                .unwrap_or(rest);
            if let Some(b64) = data.strip_prefix(";base64,") {
                mango_render::image_decode::base64_decode(b64)
                    .and_then(|bytes| String::from_utf8(bytes).ok())
            } else {
                Some(mango_render::percent_decode(data))
            }
        } else {
            None
        };
        if let Some(s) = svg_str.as_deref() {
            let (iw, ih) = mango_render::get_svg_intrinsic_dimensions(s);
            if iw.is_none() && ih.is_none() {
                no_aspect_ratio = true;
            }
        }
    }

    if decoded.is_none() {
        decoded = lookup_image(src);
    }

    // Fallback: check srcset (candidates separated by commas)
    if decoded.is_none()
        && let Some(srcset) = get_attr("srcset")
    {
        for candidate in parse_srcset_candidates(srcset) {
            let url = candidate.split_whitespace().next().unwrap_or("");
            if let Some(img) = lookup_image(url) {
                decoded = Some(img);
                break;
            }
        }
    }

    // Fallback: check data-src
    if decoded.is_none()
        && let Some(data_src) = get_attr("data-src")
    {
        decoded = lookup_image(data_src);
    }

    let mut computed_aspect_ratio = styled_node.style.aspect_ratio().filter(|&r| r > 0.0);

    let (intrinsic_width, intrinsic_height, pixels) = if let Some(img) = decoded {
        let natural_w = img.width as f32;
        let natural_h = img.height as f32;
        let aspect_ratio = if let Some(css_ratio) = computed_aspect_ratio {
            css_ratio
        } else if natural_h > 0.0 {
            natural_w / natural_h
        } else {
            1.0
        };
        computed_aspect_ratio = Some(aspect_ratio);

        let (w, h) = match (explicit_w, explicit_h) {
            (Some(ew), Some(eh)) => (ew.max(1.0), eh.max(1.0)),
            (Some(ew), None) => {
                let ew = ew.max(1.0);
                if no_aspect_ratio {
                    (ew, natural_h.max(1.0))
                } else {
                    (ew, (ew / aspect_ratio).max(1.0))
                }
            }
            (None, Some(eh)) => {
                let eh = eh.max(1.0);
                if no_aspect_ratio {
                    (natural_w.max(1.0), eh)
                } else {
                    (((eh * aspect_ratio).max(1.0)), eh)
                }
            }
            (None, None) => (natural_w.max(1.0), natural_h.max(1.0)),
        };

        let scaled = if !src.is_empty() {
            mango_render::image_decode::get_or_resize_cached(src, &img, w as u32, h as u32)
        } else {
            img.resize(w as u32, h as u32)
        };
        (w, h, scaled.pixels)
    } else {
        // Use placeholder for missing/failed images
        let aspect_ratio = computed_aspect_ratio.unwrap_or(4.0 / 3.0);
        let (w, h) = match (explicit_w, explicit_h) {
            (Some(ew), Some(eh)) => (ew.max(1.0), eh.max(1.0)),
            (Some(ew), None) => (ew.max(1.0), (ew / aspect_ratio).max(1.0)),
            (None, Some(eh)) => (((eh * aspect_ratio).max(1.0)), eh.max(1.0)),
            (None, None) => (64.0, 64.0),
        };
        let placeholder = mango_render::image_decode::create_placeholder(w as u32, h as u32);
        (w, h, placeholder.pixels)
    };

    let box_type = BoxType::ReplacedElement {
        intrinsic_width,
        intrinsic_height,
        pixels,
    };

    let mut b_style = (*styled_node.style).clone();
    if b_style.aspect_ratio().is_none()
        && !no_aspect_ratio
        && let Some(ratio) = computed_aspect_ratio
    {
        b_style.rare_box_mut().aspect_ratio = Some(ratio);
    }

    let mut b = LayoutBox::new(box_type, Some(b_style.into()));
    b.node_id = styled_node.node_id;
    b.tag_name = styled_node.tag_name.clone();
    b.attributes = styled_node.attributes.clone();

    if no_aspect_ratio {
        b.attributes
            .push(("_mango_no_aspect_ratio".into(), "1".to_string()));
    }

    if let Some(usemap) = get_attr("usemap")
        && let Some(areas) = resolve_map_areas(usemap, maps)
    {
        b.map_areas = areas;
    }

    b
}

/// Builds a layout box for `<embed>` elements.
pub fn build_embed_element(styled_node: &StyledNode) -> LayoutBox {
    let get_attr = |name: &str| -> Option<&str> {
        styled_node
            .attributes
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };

    let explicit_w: Option<f32> = match styled_node.style.width {
        Length::Px(px) if px > 0.0 => Some(px),
        _ => get_attr("width").and_then(parse_dimension_attr),
    };
    let explicit_h: Option<f32> = match styled_node.style.height {
        Length::Px(px) if px > 0.0 => Some(px),
        _ => get_attr("height").and_then(parse_dimension_attr),
    };

    let w = explicit_w.unwrap_or(300.0).max(1.0);
    let h = explicit_h.unwrap_or(150.0).max(1.0);

    let src = get_attr("src").unwrap_or("").trim();
    let decoded = if !src.is_empty() {
        if let Some(img) = mango_render::image_decode::decode_data_uri(src) {
            Some(img)
        } else {
            mango_render::image_decode::get_cached_image(src)
        }
    } else {
        None
    };

    let pixels = if let Some(img) = decoded {
        img.resize(w as u32, h as u32).pixels
    } else {
        mango_render::image_decode::create_placeholder(w as u32, h as u32).pixels
    };

    let box_type = BoxType::ReplacedElement {
        intrinsic_width: w,
        intrinsic_height: h,
        pixels,
    };

    let mut b = LayoutBox::new(box_type, Some(styled_node.style.clone()));
    b.node_id = styled_node.node_id;
    b.tag_name = styled_node.tag_name.clone();
    b.attributes = styled_node.attributes.clone();
    b
}

/// Attempts to build a [`BoxType::ReplacedElement`] for `<object>` elements if media data is valid.
#[allow(dead_code)]
pub fn try_build_object_element(styled_node: &StyledNode) -> Option<LayoutBox> {
    try_build_object_element_with_maps(styled_node, None)
}

pub fn try_build_object_element_with_maps(
    styled_node: &StyledNode,
    maps: Option<&HashMap<String, Vec<MapArea>>>,
) -> Option<LayoutBox> {
    let get_attr = |name: &str| -> Option<&str> {
        styled_node
            .attributes
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };

    let data = get_attr("data").or_else(|| get_attr("src"))?.trim();
    if data.is_empty() {
        return None;
    }

    let decoded = if let Some(img) = mango_render::image_decode::decode_data_uri(data) {
        Some(img)
    } else {
        mango_render::image_decode::get_cached_image(data)
    };

    let img = decoded?;
    let no_aspect_ratio = false;

    let explicit_w: Option<f32> = match styled_node.style.width {
        Length::Px(px) if px > 0.0 => Some(px),
        _ => get_attr("width").and_then(parse_dimension_attr),
    };
    let explicit_h: Option<f32> = match styled_node.style.height {
        Length::Px(px) if px > 0.0 => Some(px),
        _ => get_attr("height").and_then(parse_dimension_attr),
    };

    let natural_w = img.width as f32;
    let natural_h = img.height as f32;
    let aspect_ratio =
        if let Some(css_ratio) = styled_node.style.aspect_ratio().filter(|&r| r > 0.0) {
            css_ratio
        } else if natural_h > 0.0 {
            natural_w / natural_h
        } else {
            1.0
        };

    let (w, h) = match (explicit_w, explicit_h) {
        (Some(ew), Some(eh)) => (ew.max(1.0), eh.max(1.0)),
        (Some(ew), None) => (ew.max(1.0), (ew / aspect_ratio).max(1.0)),
        (None, Some(eh)) => (((eh * aspect_ratio).max(1.0)), eh.max(1.0)),
        (None, None) => (natural_w.max(1.0), natural_h.max(1.0)),
    };

    let scaled = img.resize(w as u32, h as u32);
    let box_type = BoxType::ReplacedElement {
        intrinsic_width: w,
        intrinsic_height: h,
        pixels: scaled.pixels,
    };

    let mut b = LayoutBox::new(box_type, Some(styled_node.style.clone()));
    b.node_id = styled_node.node_id;
    b.tag_name = styled_node.tag_name.clone();
    b.attributes = styled_node.attributes.clone();

    if no_aspect_ratio {
        b.attributes
            .push(("_mango_no_aspect_ratio".into(), "1".to_string()));
    }

    if let Some(usemap) = get_attr("usemap")
        && let Some(areas) = resolve_map_areas(usemap, maps)
    {
        b.map_areas = areas;
    }

    Some(b)
}

fn parse_svg_viewbox_str(s: &str) -> Option<(f32, f32, f32, f32)> {
    let mut iter = s
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse::<f32>().ok());
    let min_x = iter.next()?;
    let min_y = iter.next()?;
    let width = iter.next()?;
    let height = iter.next()?;
    if width > 0.0 && height > 0.0 {
        Some((min_x, min_y, width, height))
    } else {
        None
    }
}

/// Builds a [`ReplacedElement`](BoxType::ReplacedElement) for `<svg>` elements.
pub fn build_svg_replaced_element(styled_node: &StyledNode) -> LayoutBox {
    let get_attr = |name: &str| -> Option<&str> {
        styled_node
            .attributes
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };

    let mut intrinsic_w_opt = get_attr("width").and_then(parse_dimension_attr);
    let mut intrinsic_h_opt = get_attr("height").and_then(parse_dimension_attr);
    let mut aspect_ratio = styled_node.style.aspect_ratio().filter(|&r| r > 0.0);

    let vb_parsed = get_attr("viewBox").and_then(parse_svg_viewbox_str);
    if let Some((_, _, vb_w, vb_h)) = vb_parsed {
        if aspect_ratio.is_none() && vb_h > 0.0 {
            aspect_ratio = Some(vb_w / vb_h);
        }
        match (intrinsic_w_opt, intrinsic_h_opt) {
            (Some(w), None) if vb_w > 0.0 => {
                intrinsic_h_opt = Some(w / (vb_w / vb_h));
            }
            (None, Some(h)) if vb_h > 0.0 => {
                intrinsic_w_opt = Some(h * (vb_w / vb_h));
            }
            (None, None) => {
                intrinsic_w_opt = Some(vb_w);
                intrinsic_h_opt = Some(vb_h);
            }
            _ => {}
        }
    }

    let explicit_w: Option<f32> = match styled_node.style.width {
        Length::Px(px) if px > 0.0 => Some(px),
        _ => get_attr("width").and_then(parse_dimension_attr),
    };

    let explicit_h: Option<f32> = match styled_node.style.height {
        Length::Px(px) if px > 0.0 => Some(px),
        _ => get_attr("height").and_then(parse_dimension_attr),
    };

    let mut svg_xml_opt: Option<String> = None;
    if intrinsic_w_opt.is_none() || intrinsic_h_opt.is_none() || aspect_ratio.is_none() {
        let xml = serialize_svg_styled_node(styled_node);
        let (iw, ih) = mango_render::get_svg_intrinsic_dimensions(&xml);
        if intrinsic_w_opt.is_none() {
            intrinsic_w_opt = iw;
        }
        if intrinsic_h_opt.is_none() {
            intrinsic_h_opt = ih;
        }
        if aspect_ratio.is_none() {
            aspect_ratio = mango_render::get_svg_aspect_ratio(&xml);
        }
        svg_xml_opt = Some(xml);
    }

    let aspect_ratio = if let Some(r) = aspect_ratio {
        Some(r)
    } else if let (Some(iw), Some(ih)) = (intrinsic_w_opt, intrinsic_h_opt) {
        if ih > 0.0 { Some(iw / ih) } else { None }
    } else {
        None
    };

    let (w, h) = match (explicit_w, explicit_h) {
        (Some(ew), Some(eh)) => (ew.max(1.0), eh.max(1.0)),
        (Some(ew), None) => {
            let ew = ew.max(1.0);
            if let Some(ratio) = aspect_ratio {
                (ew, (ew / ratio).max(1.0))
            } else if let Some(ih) = intrinsic_h_opt {
                (ew, ih.max(1.0))
            } else {
                (ew, ew)
            }
        }
        (None, Some(eh)) => {
            let eh = eh.max(1.0);
            if let Some(ratio) = aspect_ratio {
                (((eh * ratio).max(1.0)), eh)
            } else if let Some(iw) = intrinsic_w_opt {
                (iw.max(1.0), eh)
            } else {
                (eh, eh)
            }
        }
        (None, None) => {
            let def_w = intrinsic_w_opt.unwrap_or(300.0);
            let def_h = intrinsic_h_opt.unwrap_or_else(|| {
                if let Some(ratio) = aspect_ratio {
                    def_w / ratio
                } else {
                    150.0
                }
            });
            (def_w.max(1.0), def_h.max(1.0))
        }
    };

    let svg_xml = svg_xml_opt.unwrap_or_else(|| serialize_svg_styled_node(styled_node));
    let current_color = styled_node.style.color;
    let decoded = mango_render::render_svg(&svg_xml, w as u32, h as u32, current_color);

    let pixels = if let Some(img) = decoded {
        img.pixels
    } else {
        mango_render::image_decode::create_placeholder(w as u32, h as u32).pixels
    };

    let intrinsic_width = intrinsic_w_opt.unwrap_or(w);
    let intrinsic_height = intrinsic_h_opt.unwrap_or(h);

    let box_type = BoxType::ReplacedElement {
        intrinsic_width,
        intrinsic_height,
        pixels,
    };

    let mut style = (*styled_node.style).clone();
    if style.aspect_ratio().is_none() {
        style.rare_box_mut().aspect_ratio = aspect_ratio;
    }
    if style.width == Length::Auto {
        if let Some(w_attr) = get_attr("width") {
            let trimmed = w_attr.trim();
            if let Some(pct) = trimmed.strip_suffix('%') {
                if let Ok(p) = pct.trim().parse::<f32>() {
                    style.width = Length::Percent(p);
                }
            } else if let Some(px) = parse_dimension_attr(trimmed) {
                style.width = Length::Px(px);
            }
        } else if explicit_h.is_some() && aspect_ratio.is_some() {
            style.width = Length::Px(w);
        } else {
            // SVG 1.1 §5.1.2: If the 'width' attribute is not specified,
            // the effect is as if a value of '100%' were specified.
            style.width = Length::Percent(100.0);
        }
    }
    if style.height == Length::Auto {
        if let Some(h_attr) = get_attr("height") {
            let trimmed = h_attr.trim();
            if let Some(pct) = trimmed.strip_suffix('%') {
                if let Ok(p) = pct.trim().parse::<f32>() {
                    style.height = Length::Percent(p);
                }
            } else if let Some(px) = parse_dimension_attr(trimmed) {
                style.height = Length::Px(px);
            }
        } else if explicit_w.is_some() && aspect_ratio.is_some() {
            style.height = Length::Px(h);
        } else if aspect_ratio.is_some() {
            // Keep the height auto so the replaced-element sizing algorithm
            // can derive it from the used width and the SVG viewBox ratio.
            // A percentage height has no definite basis in the common case
            // where the containing block's height is auto, and collapses or
            // loses the intrinsic ratio for responsive inline SVGs.
            style.height = Length::Auto;
        } else {
            // SVG 1.1 §5.1.2: If the 'height' attribute is not specified,
            // the effect is as if a value of '100%' were specified.
            style.height = Length::Percent(100.0);
        }
    }

    let mut b = LayoutBox::new(box_type, Some(std::sync::Arc::new(style)));
    b.node_id = styled_node.node_id;
    b.tag_name = styled_node.tag_name.clone();
    b.attributes = styled_node.attributes.clone();
    b
}

pub(crate) fn serialize_svg_styled_node(node: &StyledNode) -> String {
    let mut out = String::new();
    serialize_svg_recursive(node, &mut out);
    out
}

fn resolve_svg_attr_vars(
    val: &str,
    custom_props: &std::sync::Arc<mango_css::computed::CustomProperties>,
) -> String {
    if !val.contains("var(") {
        return val.to_string();
    }
    let mut result = String::with_capacity(val.len());
    let mut chars = val.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if ch == 'v' && val[i..].starts_with("var(") {
            let start = i + 4;
            let mut depth = 1;
            let mut end = start;
            for (ci, c) in val[start..].char_indices() {
                if c == '(' {
                    depth += 1;
                } else if c == ')' {
                    depth -= 1;
                    if depth == 0 {
                        end = start + ci;
                        break;
                    }
                }
            }
            if depth == 0 {
                let inside = &val[start..end];
                let mut comma_pos = None;
                let mut inner_depth = 0;
                for (ci, c) in inside.char_indices() {
                    if c == '(' {
                        inner_depth += 1;
                    } else if c == ')' {
                        inner_depth -= 1;
                    } else if c == ',' && inner_depth == 0 {
                        comma_pos = Some(ci);
                        break;
                    }
                }
                let (var_name, fallback) = if let Some(cp) = comma_pos {
                    (inside[..cp].trim(), Some(inside[cp + 1..].trim()))
                } else {
                    (inside.trim(), None)
                };

                if let Some(prop_val) = custom_props.get(var_name) {
                    let s = prop_val.to_css_string();
                    result.push_str(&resolve_svg_attr_vars(&s, custom_props));
                } else if let Some(mapped) = match var_name {
                    "--contribution-default-bgColor-0" => Some("#ebedf0"),
                    "--contribution-default-bgColor-1" => Some("#9be9a8"),
                    "--contribution-default-bgColor-2" => Some("#40c463"),
                    "--contribution-default-bgColor-3" => Some("#30a14e"),
                    "--contribution-default-bgColor-4" => Some("#216e39"),
                    "--color-calendar-graph-day-bg" => Some("#ebedf0"),
                    "--color-calendar-graph-day-L1-bg" => Some("#9be9a8"),
                    "--color-calendar-graph-day-L2-bg" => Some("#40c463"),
                    "--color-calendar-graph-day-L3-bg" => Some("#30a14e"),
                    "--color-calendar-graph-day-L4-bg" => Some("#216e39"),
                    _ => None,
                } {
                    result.push_str(mapped);
                } else if let Some(fb) = fallback {
                    result.push_str(&resolve_svg_attr_vars(fb, custom_props));
                } else {
                    result.push_str("currentColor");
                }

                while let Some(&(ci, _)) = chars.peek() {
                    if ci <= end {
                        chars.next();
                    } else {
                        break;
                    }
                }
                continue;
            }
        }
        result.push(ch);
    }
    result
}

fn serialize_svg_recursive(node: &StyledNode, out: &mut String) {
    if let Some(ref tag) = node.tag_name {
        out.push('<');
        out.push_str(tag);
        for (k, v) in &node.attributes {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            let resolved_val = if v.contains("var(") {
                resolve_svg_attr_vars(v, &node.style.custom_properties)
            } else {
                v.clone()
            };
            for ch in resolved_val.chars() {
                match ch {
                    '"' => out.push_str("&quot;"),
                    '&' => out.push_str("&amp;"),
                    '<' => out.push_str("&lt;"),
                    '>' => out.push_str("&gt;"),
                    _ => out.push(ch),
                }
            }
            out.push('"');
        }

        if let Some(fill) = node.style.fill {
            if !node
                .attributes
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("fill"))
            {
                use std::fmt::Write;
                let _ = write!(
                    out,
                    " fill=\"rgba({}, {}, {}, {})\"",
                    fill.r,
                    fill.g,
                    fill.b,
                    fill.a as f32 / 255.0
                );
            }
        }
        if let Some(stroke) = node.style.stroke {
            if !node
                .attributes
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("stroke"))
            {
                use std::fmt::Write;
                let _ = write!(
                    out,
                    " stroke=\"rgba({}, {}, {}, {})\"",
                    stroke.r,
                    stroke.g,
                    stroke.b,
                    stroke.a as f32 / 255.0
                );
            }
        }

        if node.children.is_empty() && node.text.is_none() {
            out.push_str("/>");
        } else {
            out.push('>');
            if let Some(ref t) = node.text {
                for ch in t.chars() {
                    match ch {
                        '<' => out.push_str("&lt;"),
                        '>' => out.push_str("&gt;"),
                        '&' => out.push_str("&amp;"),
                        _ => out.push(ch),
                    }
                }
            }
            for child in &node.children {
                serialize_svg_recursive(child, out);
            }
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
    }
}
