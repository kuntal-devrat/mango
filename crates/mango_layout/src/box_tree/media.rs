use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use mango_css::values::{FrameSizing, Length};

use crate::box_model::{BoxType, IFrameSandbox};
use crate::style_tree::StyledNode;

use super::builder::build_box_tree_with_maps;
use super::iframe_sizing::{
    current_document_url, get_subframe_policy, is_responsive_embedded_sizing_allowed,
    measure_iframe_content_size,
};
use super::types::{LayoutBox, MapArea, parse_dimension_attr};

#[derive(Clone, PartialEq, Eq, Hash)]
struct SubframeLayoutKey {
    src: String,
    html_hash: u64,
    html_len: usize,
    width_bits: u32,
    height_bits: u32,
    frame_sizing_key: u8,
    vertical_wm: bool,
    policy_override: Option<Option<String>>,
}

struct CachedSubframeLayout {
    html: String,
    inner_box: LayoutBox,
    intrinsic_width: f32,
    intrinsic_height: f32,
}

const MAX_SUBFRAME_LAYOUT_CACHE_ENTRIES: usize = 32;

thread_local! {
    static SUBFRAME_HTML_CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static SUBFRAME_LAYOUT_CACHE: RefCell<HashMap<SubframeLayoutKey, CachedSubframeLayout>> =
        RefCell::new(HashMap::new());
}

fn hash_html(html: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    html.hash(&mut hasher);
    hasher.finish()
}

fn frame_sizing_discriminant(fs: FrameSizing) -> u8 {
    match fs {
        FrameSizing::Auto => 0,
        FrameSizing::ContentWidth => 1,
        FrameSizing::ContentHeight => 2,
        FrameSizing::ContentInlineSize => 3,
        FrameSizing::ContentBlockSize => 4,
    }
}

fn contains_unloaded_image_or_iframe(bx: &LayoutBox) -> bool {
    match &bx.box_type {
        BoxType::ReplacedElement { pixels, .. } if pixels.is_empty() => return true,
        BoxType::IFrame { .. } => return true,
        _ => {}
    }
    bx.children.iter().any(contains_unloaded_image_or_iframe)
}

/// Registers fetched or inline HTML for an iframe subframe URL.
pub fn register_subframe_html(url: String, html: String) {
    SUBFRAME_LAYOUT_CACHE.with(|cache| {
        cache.borrow_mut().retain(|k, _| k.src != url);
    });
    SUBFRAME_HTML_CACHE.with(|cache| {
        cache.borrow_mut().insert(url, html);
    });
}

/// Retrieves registered HTML for an iframe subframe URL if available.
pub fn get_subframe_html(url: &str) -> Option<String> {
    SUBFRAME_HTML_CACHE.with(|cache| {
        let borrowed = cache.borrow();
        if let Some(h) = borrowed.get(url) {
            return Some(h.clone());
        }
        let clean = url.split(['?', '#']).next().unwrap_or(url);
        borrowed.get(clean).cloned()
    })
}

/// Clears registered subframe HTML documents, policies, and cached subframe layouts.
pub fn clear_subframe_cache() {
    SUBFRAME_HTML_CACHE.with(|cache| {
        cache.borrow_mut().clear();
    });
    SUBFRAME_LAYOUT_CACHE.with(|cache| {
        cache.borrow_mut().clear();
    });
    super::iframe_sizing::clear_subframe_policies();
}

/// Captures a snapshot of registered subframe HTML documents for worker threads.
pub(crate) fn snapshot_subframe_cache() -> Vec<(String, String)> {
    SUBFRAME_HTML_CACHE.with(|cache| {
        let borrowed = cache.borrow();
        if borrowed.is_empty() {
            Vec::new()
        } else {
            borrowed
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        }
    })
}

/// Populates the current thread's subframe cache from a worker snapshot.
pub(crate) fn apply_subframe_cache_snapshot(entries: &[(String, String)]) {
    if entries.is_empty() {
        return;
    }
    SUBFRAME_HTML_CACHE.with(|cache| {
        let mut borrowed = cache.borrow_mut();
        for (url, html) in entries {
            borrowed.entry(url.clone()).or_insert_with(|| html.clone());
        }
    });
}

/// Builds a [`BoxType::IFrame`] layout box for `<iframe>` elements.
///
/// Implements HTML5 §4.8.5 `<iframe>`:
/// - Resolves intrinsic dimensions (default 300×150 per HTML5 spec, overridden by width/height attributes or CSS)
/// - Extracts security sandbox settings ([`IFrameSandbox`])
/// - Parses and lays out inner document from `srcdoc` or `data:text/html` into child boxes
/// - Sets navigation target for interactive click-through
pub fn build_iframe_element_with_maps(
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

    let src = get_attr("src").unwrap_or("").trim().to_string();
    let srcdoc = get_attr("srcdoc").map(|s| s.to_string());
    let sandbox = IFrameSandbox::from_attribute(get_attr("sandbox"));

    // Standard HTML5 iframe defaults to 300x150. Presentational width/height attributes
    // already participate in CSS cascade via Origin::PresentationalHint so `width: revert`
    // cleanly restores the natural 300x150 default.
    // Fall back to attribute parsing only for synthetic nodes (`node_id.is_none()`).
    let mut intrinsic_width = 300.0f32;
    let mut intrinsic_height = 150.0f32;

    match styled_node.style.width {
        Length::Px(px) if px > 0.0 => intrinsic_width = px,
        _ if styled_node.node_id.is_none() => {
            if let Some(w) = get_attr("width")
                .and_then(|s| s.trim().trim_end_matches("px").parse::<f32>().ok())
                .filter(|&w| w > 0.0)
            {
                intrinsic_width = w;
            }
        }
        _ => {}
    }
    match styled_node.style.height {
        Length::Px(px) if px > 0.0 => intrinsic_height = px,
        _ if styled_node.node_id.is_none() => {
            if let Some(h) = get_attr("height")
                .and_then(|s| s.trim().trim_end_matches("px").parse::<f32>().ok())
                .filter(|&h| h > 0.0)
            {
                intrinsic_height = h;
            }
        }
        _ => {}
    }

    let box_type = BoxType::IFrame {
        src: src.clone(),
        srcdoc: srcdoc.clone(),
        sandbox,
        intrinsic_width,
        intrinsic_height,
    };

    let mut b = LayoutBox::new(box_type, Some(styled_node.style.clone()));
    b.node_id = styled_node.node_id;
    b.tag_name = styled_node.tag_name.clone();
    b.attributes = styled_node.attributes.clone();

    // If src is a link/URL, set link target for navigation when clicked if no interactive children
    if !src.is_empty() && !src.starts_with("data:") && src != "about:blank" {
        b.link_target = Some(src.clone());
    }

    // Build nested browsing context content:
    // 1. If `srcdoc` is provided, parse and lay out inner document
    // 2. If `src` is `data:text/html,...`, decode and lay out
    // 3. If `src` is in the subframe cache (prefetched, live, or dynamic frame), parse and lay out
    // 4. If `src` is a relative local file and base_dir is known, read and lay out
    let inner_html = if let Some(ref doc_html) = srcdoc {
        Some((doc_html.clone(), None))
    } else if src.starts_with("data:text/html") {
        decode_data_uri_html(&src).map(|h| (h, None))
    } else if let Some(sub_html) = get_subframe_html(&src) {
        Some((sub_html, None))
    } else if let Some(base_dir) = crate::style_tree::current_document_base_dir() {
        let clean_src = if let Some(idx) = src.find("{{location[path]}}/") {
            let rest = &src[idx + "{{location[path]}}/".len()..];
            rest.strip_prefix("../").unwrap_or(rest)
        } else if let Some(idx) = src.find("{{location[path]}}") {
            let rest = &src[idx + "{{location[path]}}".len()..];
            rest.strip_prefix("/../")
                .or_else(|| rest.strip_prefix('/'))
                .unwrap_or(rest)
        } else if let Some(r) = src.rfind("}}/") {
            &src[r + 3..]
        } else {
            src.as_str()
        };
        let clean_src = clean_src.split(['?', '#']).next().unwrap_or(clean_src);
        let candidate = base_dir.join(clean_src);
        if candidate.exists() {
            let p = candidate.parent().map(std::path::Path::to_path_buf);
            std::fs::read_to_string(&candidate).ok().map(|h| (h, p))
        } else if clean_src.starts_with('/') {
            let trimmed = clean_src.trim_start_matches('/');
            let cand = base_dir.join(trimmed);
            if cand.exists() {
                let p = cand.parent().map(std::path::Path::to_path_buf);
                std::fs::read_to_string(&cand).ok().map(|h| (h, p))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    if let Some((html, child_base_dir)) = inner_html {
        let frame_sizing = styled_node.style.frame_sizing();
        let is_vertical = styled_node.style.writing_mode.is_vertical();
        let is_srcdoc = srcdoc.is_some();
        let policy_override = if is_srcdoc {
            None
        } else {
            get_subframe_policy(&src)
        };
        let can_cache = child_base_dir.is_none() && maps.is_none_or(|m| m.is_empty());
        let cache_key = if can_cache {
            Some(SubframeLayoutKey {
                src: src.clone(),
                html_hash: hash_html(&html),
                html_len: html.len(),
                width_bits: intrinsic_width.to_bits(),
                height_bits: intrinsic_height.to_bits(),
                frame_sizing_key: frame_sizing_discriminant(frame_sizing),
                vertical_wm: is_vertical,
                policy_override: policy_override.clone(),
            })
        } else {
            None
        };

        let cached_hit = cache_key.as_ref().and_then(|key| {
            SUBFRAME_LAYOUT_CACHE.with(|cache| {
                cache.borrow().get(key).and_then(|entry| {
                    if entry.html == html {
                        Some((
                            entry.inner_box.clone(),
                            entry.intrinsic_width,
                            entry.intrinsic_height,
                        ))
                    } else {
                        None
                    }
                })
            })
        });

        if let Some((cached_box, cached_w, cached_h)) = cached_hit {
            if let BoxType::IFrame {
                intrinsic_width: ref mut iw,
                intrinsic_height: ref mut ih,
                ..
            } = b.box_type
            {
                *iw = cached_w;
                *ih = cached_h;
            }
            b.children.push(cached_box);
        } else {
            let prev_base_dir = crate::style_tree::current_document_base_dir();
            if let Some(cbd) = child_base_dir {
                crate::style_tree::set_current_document_base_dir(Some(cbd));
            }
            let (saved_vw, saved_vh) = mango_css::get_current_viewport();
            let inner_doc = mango_html::parse_html(&html);
            let inner_sheets = crate::extract_style_elements(&inner_doc);
            let inner_sheet_refs: Vec<&mango_css::Stylesheet> = inner_sheets.iter().collect();
            if let Some(inner_styled_root) = crate::style_tree::build_style_tree_with_size(
                &inner_doc,
                &inner_sheet_refs,
                intrinsic_width,
                intrinsic_height,
            ) {
                let mut inner_box = build_box_tree_with_maps(&inner_styled_root, maps);
                let inner_cb = crate::dimensions::Dimensions::new(mango_core::Rect::new(
                    0.0,
                    0.0,
                    intrinsic_width,
                    intrinsic_height,
                ));
                let mut inner_float_ctx = crate::float::FloatContext::new();
                crate::block_flow::layout_block(&mut inner_box, &inner_cb, &mut inner_float_ctx);

                if frame_sizing != FrameSizing::Auto {
                    let resizes_w = matches!(
                        frame_sizing,
                        FrameSizing::ContentWidth
                            | FrameSizing::ContentInlineSize
                            | FrameSizing::ContentBlockSize
                    ) && match frame_sizing {
                        FrameSizing::ContentWidth => true,
                        FrameSizing::ContentInlineSize => !is_vertical,
                        FrameSizing::ContentBlockSize => is_vertical,
                        _ => false,
                    };
                    let resizes_h = match frame_sizing {
                        FrameSizing::ContentHeight => true,
                        FrameSizing::ContentInlineSize => is_vertical,
                        FrameSizing::ContentBlockSize => !is_vertical,
                        _ => false,
                    };
                    if resizes_w || resizes_h {
                        let parent_url = current_document_url();
                        if is_responsive_embedded_sizing_allowed(
                            &inner_doc,
                            &src,
                            is_srcdoc,
                            parent_url.as_deref(),
                            policy_override.as_ref(),
                        ) {
                            let (content_w, content_h) = measure_iframe_content_size(&inner_box);
                            let prev_w = intrinsic_width;
                            let prev_h = intrinsic_height;
                            if resizes_w {
                                intrinsic_width = content_w;
                            }
                            if resizes_h {
                                intrinsic_height = content_h;
                            }
                            if let BoxType::IFrame {
                                intrinsic_width: ref mut iw,
                                intrinsic_height: ref mut ih,
                                ..
                            } = b.box_type
                            {
                                *iw = intrinsic_width;
                                *ih = intrinsic_height;
                            }
                            if (intrinsic_width - prev_w).abs() > 0.5
                                || (intrinsic_height - prev_h).abs() > 0.5
                            {
                                if let Some(resized_styled) =
                                    crate::style_tree::build_style_tree_with_size(
                                        &inner_doc,
                                        &inner_sheet_refs,
                                        intrinsic_width,
                                        intrinsic_height,
                                    )
                                {
                                    let mut resized_box =
                                        build_box_tree_with_maps(&resized_styled, maps);
                                    let resized_cb =
                                        crate::dimensions::Dimensions::new(mango_core::Rect::new(
                                            0.0,
                                            0.0,
                                            intrinsic_width,
                                            intrinsic_height,
                                        ));
                                    let mut resized_float_ctx = crate::float::FloatContext::new();
                                    crate::block_flow::layout_block(
                                        &mut resized_box,
                                        &resized_cb,
                                        &mut resized_float_ctx,
                                    );
                                    inner_box = resized_box;
                                }
                            }
                        }
                    }
                }

                if let Some(key) = cache_key
                    && !contains_unloaded_image_or_iframe(&inner_box)
                {
                    SUBFRAME_LAYOUT_CACHE.with(|cache| {
                        let mut map = cache.borrow_mut();
                        if map.len() >= MAX_SUBFRAME_LAYOUT_CACHE_ENTRIES {
                            map.clear();
                        }
                        map.insert(
                            key,
                            CachedSubframeLayout {
                                html,
                                inner_box: inner_box.clone(),
                                intrinsic_width,
                                intrinsic_height,
                            },
                        );
                    });
                }

                b.children.push(inner_box);
            }
            mango_css::set_current_viewport(saved_vw, saved_vh);
            crate::style_tree::set_current_document_base_dir(prev_base_dir);
        }
    } else {
        // Fallback content inside <iframe>...</iframe> for older/unsupported frame markup
        for child in &styled_node.children {
            b.children.push(build_box_tree_with_maps(child, maps));
        }
    }

    b
}

/// Decodes an inline HTML data URI (`data:text/html,...` or `data:text/html;base64,...`).
fn decode_data_uri_html(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("data:")?;
    let comma_pos = rest.find(',')?;
    let metadata = &rest[..comma_pos];
    let payload = &rest[comma_pos + 1..];

    if metadata.contains(";base64") {
        std::str::from_utf8(payload.as_bytes())
            .ok()
            .and_then(mango_core::base64_decode)
            .and_then(|bytes| String::from_utf8(bytes).ok())
    } else {
        Some(percent_decode_str(payload))
    }
}

fn percent_decode_str(input: &str) -> String {
    let mut out = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) =
                u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16)
            {
                out.push(b);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

/// Builds a [`BoxType::Video`] layout box for `<video>` elements.
///
/// Implements HTML5 §4.8.9 `<video>`:
/// - Resolves `src` from element attributes or child `<source>` elements
/// - Resolves and decodes `poster` image (supports `data:` URIs and cached HTTP URLs)
/// - Extracts playback controls (`controls`, `autoplay`, `loop`, `muted`) and runtime state
/// - Resolves intrinsic dimensions (defaults to 300×150 per HTML5 spec, or poster dimensions, overridden by CSS/attributes)
pub fn build_video_element_with_maps(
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

    // 1. Resolve source: check element attribute first, then child <source> elements
    let mut src = get_attr("src").unwrap_or("").trim().to_string();
    if src.is_empty() {
        for child in &styled_node.children {
            if child.tag_name.as_deref() == Some("source")
                && let Some((_, s)) = child
                    .attributes
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("src"))
            {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    src = trimmed.to_string();
                    break;
                }
            }
        }
    }

    // 2. Resolve poster image
    let poster = get_attr("poster").map(|s| s.trim().to_string());
    let mut poster_pixels = None;
    let mut poster_width = 0u32;
    let mut poster_height = 0u32;

    if let Some(ref poster_url) = poster {
        if poster_url.starts_with("data:image/") {
            if let Some(decoded) = mango_image::decode_data_uri(poster_url) {
                poster_width = decoded.width;
                poster_height = decoded.height;
                poster_pixels = Some(decoded.pixels);
            }
        } else if let Some(cached) = mango_image::get_cached_image(poster_url) {
            poster_width = cached.width;
            poster_height = cached.height;
            poster_pixels = Some(cached.pixels);
        }
    }

    // 3. Flags and runtime state
    let has_controls = get_attr("controls").is_some()
        || styled_node
            .attributes
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("controls"));
    let autoplay = get_attr("autoplay").is_some()
        || styled_node
            .attributes
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("autoplay"));
    let is_loop = get_attr("loop").is_some()
        || styled_node
            .attributes
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("loop"));
    let is_muted = get_attr("muted").is_some()
        || get_attr("data-mango-muted") == Some("true")
        || styled_node
            .attributes
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("muted"));

    let is_playing = get_attr("data-mango-playing") == Some("true")
        || (autoplay && get_attr("data-mango-playing") != Some("false"));
    let current_time = get_attr("data-mango-time")
        .and_then(|t| t.parse().ok())
        .unwrap_or(0.0f32);
    let duration = get_attr("data-mango-duration")
        .and_then(|d| d.parse().ok())
        .unwrap_or(if !src.is_empty() { 180.0f32 } else { 0.0f32 });

    // 4. Default dimensions (300x150 per HTML5 spec, or poster dimensions)
    let mut intrinsic_width = if poster_width > 0 {
        poster_width as f32
    } else {
        300.0f32
    };
    let mut intrinsic_height = if poster_height > 0 {
        poster_height as f32
    } else {
        150.0f32
    };

    if let Some(w_attr) = get_attr("width")
        && let Some(w) = parse_dimension_attr(w_attr)
        && w > 0.0
    {
        intrinsic_width = w;
    }
    if let Some(h_attr) = get_attr("height")
        && let Some(h) = parse_dimension_attr(h_attr)
        && h > 0.0
    {
        intrinsic_height = h;
    }

    match styled_node.style.width {
        Length::Px(px) if px > 0.0 => intrinsic_width = px,
        _ => {}
    }
    match styled_node.style.height {
        Length::Px(px) if px > 0.0 => intrinsic_height = px,
        _ => {}
    }

    let box_type = BoxType::Video {
        src,
        poster,
        has_controls,
        autoplay,
        is_loop,
        is_muted,
        is_playing,
        current_time,
        duration,
        intrinsic_width,
        intrinsic_height,
        poster_pixels,
        poster_width,
        poster_height,
    };

    let mut b = LayoutBox::new(box_type, Some(styled_node.style.clone()));
    b.node_id = styled_node.node_id;
    b.tag_name = styled_node.tag_name.clone();
    b.attributes = styled_node.attributes.clone();

    // Preserve child nodes (e.g. <track>, fallback text)
    for child in &styled_node.children {
        b.children.push(build_box_tree_with_maps(child, maps));
    }
    b
}

/// Builds a [`BoxType::Audio`] layout box for `<audio>` elements.
///
/// Implements HTML5 §4.8.10 `<audio>`:
/// - Resolves `src` from element attributes or child `<source>` elements
/// - Extracts controls and playback state
/// - Sized to standard 300×36 bar when controls are enabled, or 0×0 / hidden when without controls
pub fn build_audio_element_with_maps(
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

    let mut src = get_attr("src").unwrap_or("").trim().to_string();
    if src.is_empty() {
        for child in &styled_node.children {
            if child.tag_name.as_deref() == Some("source")
                && let Some((_, s)) = child
                    .attributes
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("src"))
            {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    src = trimmed.to_string();
                    break;
                }
            }
        }
    }

    let has_controls = get_attr("controls").is_some()
        || styled_node
            .attributes
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("controls"));
    let autoplay = get_attr("autoplay").is_some()
        || styled_node
            .attributes
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("autoplay"));
    let is_loop = get_attr("loop").is_some()
        || styled_node
            .attributes
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("loop"));
    let is_muted = get_attr("muted").is_some()
        || get_attr("data-mango-muted") == Some("true")
        || styled_node
            .attributes
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("muted"));

    let is_playing = get_attr("data-mango-playing") == Some("true")
        || (autoplay && get_attr("data-mango-playing") != Some("false"));
    let current_time = get_attr("data-mango-time")
        .and_then(|t| t.parse().ok())
        .unwrap_or(0.0f32);
    let duration = get_attr("data-mango-duration")
        .and_then(|d| d.parse().ok())
        .unwrap_or(if !src.is_empty() { 210.0f32 } else { 0.0f32 });

    let mut intrinsic_width = if has_controls { 300.0f32 } else { 0.0f32 };
    let mut intrinsic_height = if has_controls { 36.0f32 } else { 0.0f32 };

    match styled_node.style.width {
        Length::Px(px) if px > 0.0 => intrinsic_width = px,
        _ => {}
    }
    match styled_node.style.height {
        Length::Px(px) if px > 0.0 => intrinsic_height = px,
        _ => {}
    }

    let box_type = BoxType::Audio {
        src,
        has_controls,
        autoplay,
        is_loop,
        is_muted,
        is_playing,
        current_time,
        duration,
        intrinsic_width,
        intrinsic_height,
    };

    let mut b = LayoutBox::new(box_type, Some(styled_node.style.clone()));
    b.node_id = styled_node.node_id;
    b.tag_name = styled_node.tag_name.clone();
    b.attributes = styled_node.attributes.clone();

    for child in &styled_node.children {
        b.children.push(build_box_tree_with_maps(child, maps));
    }
    b
}

/// Builds a [`BoxType::Canvas`] layout box for `<canvas>` elements.
///
/// Implements HTML5 §4.12.5 `<canvas>`:
/// - Resolves pixel dimensions from width/height attributes or CSS styles (defaulting to 300×150)
/// - Queries the global canvas store for backing pixel data
/// - Fallback child content is NOT rendered to page layout per specification
pub fn build_canvas_element(styled_node: &StyledNode) -> LayoutBox {
    let get_attr = |name: &str| -> Option<&str> {
        styled_node
            .attributes
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };

    let mut width = 300u32;
    let mut height = 150u32;

    if let Some(w_attr) = get_attr("width")
        && let Some(w) = parse_dimension_attr(w_attr)
        && w > 0.0
    {
        width = w as u32;
    }
    if let Some(h_attr) = get_attr("height")
        && let Some(h) = parse_dimension_attr(h_attr)
        && h > 0.0
    {
        height = h as u32;
    }

    let canvas_key = styled_node.canvas_key;

    // If canvas is already instantiated in CANVAS_REGISTRY, retrieve its actual buffer & dimensions
    let mut pixels = None;
    if let Some(key) = canvas_key
        && let Some((cw, ch, c_pixels)) = mango_canvas::get_canvas_pixels(key)
    {
        width = cw;
        height = ch;
        pixels = Some(c_pixels);
    }

    let intrinsic_width = width as f32;
    let intrinsic_height = height as f32;

    let box_type = BoxType::Canvas {
        canvas_key,
        width,
        height,
        intrinsic_width,
        intrinsic_height,
        pixels,
    };

    let mut b = LayoutBox::new(box_type, Some(styled_node.style.clone()));
    b.node_id = styled_node.node_id;
    b.tag_name = styled_node.tag_name.clone();
    b.attributes = styled_node.attributes.clone();
    // Do NOT push children: canvas child nodes are fallback content only!
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_subframe_layout_cache_hit_and_invalidation() {
        clear_subframe_cache();

        let iframe_url = "https://mango-browser.internal/cached-frame.html";
        register_subframe_html(
            iframe_url.to_string(),
            "<!DOCTYPE html><html><body><p>Version 1</p></body></html>".to_string(),
        );

        let doc = mango_html::parse_html(&format!(
            "<!DOCTYPE html><html><body><iframe src=\"{iframe_url}\" width=\"320\" height=\"180\"></iframe></body></html>"
        ));
        let styled = crate::style_tree::build_style_tree(&doc, &[]).expect("style tree");

        let cache_len = || SUBFRAME_LAYOUT_CACHE.with(|c| c.borrow().len());
        assert_eq!(cache_len(), 0);

        // First layout populates the subframe layout cache.
        let box1 = build_box_tree_with_maps(&styled, None);
        assert_eq!(cache_len(), 1);

        // Second layout hits the cached subframe box without adding a duplicate entry.
        let box2 = build_box_tree_with_maps(&styled, None);
        assert_eq!(cache_len(), 1);
        assert_eq!(box1.children.len(), box2.children.len());

        // Updating subframe HTML invalidates stale cached layout entries for that URL.
        register_subframe_html(
            iframe_url.to_string(),
            "<!DOCTYPE html><html><body><p>Version 2</p></body></html>".to_string(),
        );
        assert_eq!(cache_len(), 0);

        // Rebuilding repopulates the cache with the updated markup.
        let _box3 = build_box_tree_with_maps(&styled, None);
        assert_eq!(cache_len(), 1);

        clear_subframe_cache();
        assert_eq!(cache_len(), 0);
    }
}
