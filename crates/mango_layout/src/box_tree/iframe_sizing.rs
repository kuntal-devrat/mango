//! Responsive iframe origin policy & content-size resolution (CSS Sizing Level 4).

use std::cell::RefCell;
use std::collections::HashMap;

use mango_css::values::{Display, Length};
use mango_html::dom::{Document, NodeData, NodeId};

use super::types::LayoutBox;

thread_local! {
    static SUBFRAME_POLICY_CACHE: RefCell<HashMap<String, Option<String>>> = RefCell::new(HashMap::new());
    static PARENT_DOC_URL: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Registers the frozen `<meta name="responsive-embedded-sizing">` policy for a subframe URL.
pub fn register_subframe_policy(url: String, policy: Option<String>) {
    SUBFRAME_POLICY_CACHE.with(|cache| {
        let mut borrowed = cache.borrow_mut();
        borrowed.insert(url.clone(), policy.clone());
        let clean = url.split(['?', '#']).next().unwrap_or(&url);
        if clean != url {
            borrowed.insert(clean.to_string(), policy);
        }
    });
}

/// Retrieves a previously registered subframe policy override if present.
pub fn get_subframe_policy(url: &str) -> Option<Option<String>> {
    SUBFRAME_POLICY_CACHE.with(|cache| {
        let borrowed = cache.borrow();
        if let Some(p) = borrowed.get(url) {
            return Some(p.clone());
        }
        let clean = url.split(['?', '#']).next().unwrap_or(url);
        borrowed.get(clean).cloned()
    })
}

/// Clears all registered subframe policies.
pub fn clear_subframe_policies() {
    SUBFRAME_POLICY_CACHE.with(|cache| {
        cache.borrow_mut().clear();
    });
}

pub(crate) fn snapshot_subframe_policies() -> Vec<(String, Option<String>)> {
    SUBFRAME_POLICY_CACHE.with(|cache| {
        let borrowed = cache.borrow();
        borrowed
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    })
}

pub(crate) fn apply_subframe_policies_snapshot(entries: &[(String, Option<String>)]) {
    if entries.is_empty() {
        return;
    }
    SUBFRAME_POLICY_CACHE.with(|cache| {
        let mut borrowed = cache.borrow_mut();
        for (url, policy) in entries {
            borrowed
                .entry(url.clone())
                .or_insert_with(|| policy.clone());
        }
    });
}

/// Sets the active thread's parent document URL for same-origin and allow-origins checks.
pub fn set_current_document_url(url: Option<String>) {
    PARENT_DOC_URL.with(|u| {
        *u.borrow_mut() = url;
    });
}

/// Returns the active thread's parent document URL if known.
pub fn current_document_url() -> Option<String> {
    PARENT_DOC_URL.with(|u| u.borrow().clone())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedOrigin {
    scheme: String,
    host: String,
    port: Option<u16>,
    is_opaque: bool,
}

impl ParsedOrigin {
    fn default_port(scheme: &str) -> Option<u16> {
        match scheme {
            "http" => Some(80),
            "https" => Some(443),
            _ => None,
        }
    }

    fn effective_port(&self) -> Option<u16> {
        self.port.or_else(|| Self::default_port(&self.scheme))
    }

    fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let colon_slash = trimmed.find("://")?;
        let scheme = trimmed[..colon_slash].to_ascii_lowercase();
        let after_scheme = &trimmed[colon_slash + 3..];
        let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
        let host_port = authority.rsplit('@').next().unwrap_or(authority);
        if host_port.is_empty() {
            return Some(Self {
                scheme,
                host: String::new(),
                port: None,
                is_opaque: true,
            });
        }
        let (host, port) = if let Some(rest) = host_port.strip_prefix('[') {
            if let Some(close) = rest.find(']') {
                let h = &rest[..close];
                let p = rest[close + 1..]
                    .strip_prefix(':')
                    .and_then(|s| s.parse::<u16>().ok());
                (h.to_ascii_lowercase(), p)
            } else {
                (host_port.to_ascii_lowercase(), None)
            }
        } else if let Some((h, p_str)) = host_port.rsplit_once(':') {
            if let Ok(p) = p_str.parse::<u16>() {
                (h.to_ascii_lowercase(), Some(p))
            } else {
                (host_port.to_ascii_lowercase(), None)
            }
        } else {
            (host_port.to_ascii_lowercase(), None)
        };
        Some(Self {
            scheme,
            host,
            port,
            is_opaque: false,
        })
    }
}

fn resolve_child_origin(
    child_src: &str,
    is_srcdoc: bool,
    parent_origin: Option<&ParsedOrigin>,
) -> Option<ParsedOrigin> {
    if is_srcdoc || child_src.is_empty() || child_src.eq_ignore_ascii_case("about:blank") {
        return parent_origin.cloned();
    }
    if child_src.starts_with("data:") {
        return Some(ParsedOrigin {
            scheme: "data".to_string(),
            host: String::new(),
            port: None,
            is_opaque: true,
        });
    }
    if child_src.contains("://") {
        ParsedOrigin::parse(child_src)
    } else {
        // Relative URL inherits parent origin.
        parent_origin.cloned()
    }
}

/// Extracts the `content` attribute of the first `<meta name="responsive-embedded-sizing">`
/// inside `<head>` of a parsed HTML document.
pub fn extract_head_meta_policy(doc: &Document) -> Option<String> {
    fn find_head(doc: &Document, nid: NodeId) -> Option<NodeId> {
        if let Some(node) = doc.get(nid)
            && let NodeData::Element(el) = &node.data
            && el.tag_name.eq_ignore_ascii_case("head")
        {
            return Some(nid);
        }
        for child in doc.children(nid) {
            if let Some(found) = find_head(doc, child.id) {
                return Some(found);
            }
        }
        None
    }

    fn find_meta_in_subtree(doc: &Document, nid: NodeId) -> Option<Option<String>> {
        if let Some(node) = doc.get(nid)
            && let NodeData::Element(el) = &node.data
            && el.tag_name.eq_ignore_ascii_case("meta")
            && el
                .get_attribute("name")
                .is_some_and(|n| n.trim().eq_ignore_ascii_case("responsive-embedded-sizing"))
        {
            return Some(el.get_attribute("content").map(|c| c.trim().to_string()));
        }
        for child in doc.children(nid) {
            if let Some(res) = find_meta_in_subtree(doc, child.id) {
                return Some(res);
            }
        }
        None
    }

    let head_id = find_head(doc, doc.root())?;
    find_meta_in_subtree(doc, head_id).flatten()
}

fn origin_matches_token(
    token: &str,
    parent: Option<&ParsedOrigin>,
    child: Option<&ParsedOrigin>,
) -> bool {
    let tok = token.trim();
    if tok.is_empty() || tok.eq_ignore_ascii_case("'none'") || tok.eq_ignore_ascii_case("none") {
        return false;
    }
    if tok == "*" {
        return true;
    }
    if tok.eq_ignore_ascii_case("'self'") || tok.eq_ignore_ascii_case("self") {
        if let (Some(p), Some(c)) = (parent, child) {
            return !p.is_opaque
                && !c.is_opaque
                && p.scheme == c.scheme
                && p.host == c.host
                && p.effective_port() == c.effective_port();
        }
        // In local unit/file-based tests without URLs, treat srcdoc/relative frames as same-origin.
        return parent.is_none() && child.is_none();
    }
    let Some(p) = parent else {
        return false;
    };
    if p.is_opaque {
        return false;
    }
    if let Some(scheme_only) = tok.strip_suffix(':')
        && !scheme_only.is_empty()
        && !scheme_only.contains('/')
    {
        return p.scheme.eq_ignore_ascii_case(scheme_only);
    }

    // Parse CSP-style host/origin pattern: [scheme://][*.]host[:port|*][/*]
    let (scheme_pat, rest) = if let Some(idx) = tok.find("://") {
        (Some(&tok[..idx]), &tok[idx + 3..])
    } else {
        (None, tok)
    };
    if let Some(sp) = scheme_pat
        && !p.scheme.eq_ignore_ascii_case(sp)
    {
        return false;
    }
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    let (host_pat, port_pat) = if let Some((h, pr)) = host_port.rsplit_once(':') {
        (h, Some(pr))
    } else {
        (host_port, None)
    };
    if let Some(pr) = port_pat {
        if pr != "*" {
            let Ok(expected_port) = pr.parse::<u16>() else {
                return false;
            };
            if p.effective_port() != Some(expected_port) {
                return false;
            }
        }
    } else if scheme_pat.is_some() && p.effective_port() != ParsedOrigin::default_port(&p.scheme) {
        return false;
    }

    let host_lower = host_pat.to_ascii_lowercase();
    if let Some(suffix) = host_lower.strip_prefix("*.") {
        !suffix.is_empty() && p.host.ends_with(&format!(".{suffix}"))
    } else {
        p.host == host_lower
    }
}

/// Evaluates whether a `<meta name="responsive-embedded-sizing">` policy allows `parent_url`.
pub fn is_responsive_embedded_sizing_allowed(
    inner_doc: &Document,
    child_src: &str,
    is_srcdoc: bool,
    parent_url: Option<&str>,
    policy_override: Option<&Option<String>>,
) -> bool {
    let policy_str = match policy_override {
        Some(opt) => opt.clone(),
        None => extract_head_meta_policy(inner_doc),
    };
    let Some(content) = policy_str else {
        return false;
    };
    let parent_origin = parent_url.and_then(ParsedOrigin::parse);
    let child_origin = resolve_child_origin(child_src, is_srcdoc, parent_origin.as_ref());

    for directive in content.split(';') {
        let trimmed = directive.trim();
        let Some((name, val)) = trimmed.split_once('=') else {
            continue;
        };
        if name.trim() != "allow-origins" {
            continue;
        }
        let val = val.trim();
        if val.is_empty() {
            return false;
        }
        return val
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|t| !t.is_empty())
            .any(|tok| origin_matches_token(tok, parent_origin.as_ref(), child_origin.as_ref()));
    }
    false
}

/// Measures natural content `(width, height)` of a laid-out iframe inner `<html>` box.
pub fn measure_iframe_content_size(root: &LayoutBox) -> (f32, f32) {
    let root_style = root.style.as_ref();
    let root_w_auto = root_style.is_none_or(|s| s.width == Length::Auto);
    let root_h_auto = root_style.is_none_or(|s| s.height == Length::Auto);
    let root_vertical = root_style.is_some_and(|s| s.writing_mode.is_vertical());

    let measured_h = if !root_h_auto || !root_vertical {
        let mut max_h = root.dimensions.margin_box().bottom().max(0.0);
        collect_max_descendant_bottom(root, &mut max_h);
        max_h
    } else {
        let mut max_child_b = 0.0f32;
        for c in &root.children {
            collect_max_descendant_bottom(c, &mut max_child_b);
        }
        let non_content = root.dimensions.margin.vertical()
            + root.dimensions.padding.vertical()
            + root.dimensions.border.vertical();
        max_child_b.max(non_content)
    };

    let measured_w = if !root_w_auto {
        // Explicit `width` on `<html>`: use its border-box width (+ explicit non-auto margins),
        // NOT `dimensions.margin_box()` which absorbs CSS 2.1 §10.3.3 overconstrained underflow!
        let explicit_ml = root_style
            .filter(|s| s.margin_left != Length::Auto)
            .map_or(0.0, |s| {
                s.margin_left.to_px(s.font_size, s.root_font_size, 0.0)
            });
        let explicit_mr = root_style
            .filter(|s| s.margin_right != Length::Auto)
            .map_or(0.0, |s| {
                s.margin_right.to_px(s.font_size, s.root_font_size, 0.0)
            });
        let mut max_w = (root.dimensions.border_box().width() + explicit_ml + explicit_mr).max(0.0);
        collect_max_descendant_right(root, false, &mut max_w);
        max_w
    } else {
        let mut max_w = 0.0f32;
        collect_max_descendant_right(root, false, &mut max_w);
        max_w
    };

    (measured_w.max(0.0), measured_h.max(0.0))
}

fn collect_max_descendant_bottom(node: &LayoutBox, max_b: &mut f32) {
    if node
        .style
        .as_ref()
        .is_some_and(|s| s.display == Display::None)
    {
        return;
    }
    let is_doc_wrapper = matches!(node.tag_name.as_deref(), Some("html") | Some("body"))
        && node.style.as_ref().is_none_or(|s| s.height == Length::Auto);
    if !is_doc_wrapper {
        *max_b = max_b.max(node.dimensions.margin_box().bottom());
    }
    for c in &node.children {
        collect_max_descendant_bottom(c, max_b);
    }
}

fn explicit_margin_box_right(node: &LayoutBox) -> f32 {
    let base = node.dimensions.border_box().right();
    let explicit_mr = node
        .style
        .as_ref()
        .filter(|s| s.margin_right != Length::Auto)
        .map_or(0.0, |s| {
            s.margin_right.to_px(s.font_size, s.root_font_size, 0.0)
        });
    base + explicit_mr
}

fn collect_max_descendant_right(node: &LayoutBox, include_root_wrapper: bool, max_r: &mut f32) {
    if node
        .style
        .as_ref()
        .is_some_and(|s| s.display == Display::None)
    {
        return;
    }
    let tag = node.tag_name.as_deref();
    let is_wrapper = !include_root_wrapper
        && matches!(tag, Some("html") | Some("body"))
        && node.style.as_ref().is_none_or(|s| s.width == Length::Auto);
    if !is_wrapper {
        if let Some(txt) = node.text() {
            let trimmed = txt.trim();
            if !trimmed.is_empty() {
                *max_r = max_r.max(explicit_margin_box_right(node));
            }
        } else if node.box_type.is_replaced()
            || node.style.as_ref().is_some_and(|s| s.width != Length::Auto)
            || (node.children.is_empty() && node.dimensions.border_box().width() > 0.0)
        {
            *max_r = max_r.max(explicit_margin_box_right(node));
        } else {
            let explicit_mr = node
                .style
                .as_ref()
                .filter(|s| s.margin_right != Length::Auto)
                .map_or(0.0, |s| {
                    s.margin_right.to_px(s.font_size, s.root_font_size, 0.0)
                });
            let non_content_right = node.dimensions.content.origin.x
                + node.dimensions.padding.right
                + node.dimensions.border.right
                + explicit_mr;
            *max_r = max_r.max(non_content_right);
        }
    } else if matches!(tag, Some("html") | Some("body")) {
        let explicit_mr = node
            .style
            .as_ref()
            .filter(|s| s.margin_right != Length::Auto)
            .map_or(0.0, |s| {
                s.margin_right.to_px(s.font_size, s.root_font_size, 0.0)
            });
        let non_content_right = node.dimensions.content.origin.x
            + node.dimensions.padding.right
            + node.dimensions.border.right
            + explicit_mr;
        *max_r = max_r.max(non_content_right);
    }
    for c in &node.children {
        collect_max_descendant_right(c, include_root_wrapper, max_r);
    }
}
