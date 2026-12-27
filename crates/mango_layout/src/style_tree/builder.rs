use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::box_tree::CompactAttributes;
use mango_core::Atom;
use mango_css::computed::{
    ComputedStyle, compute_pseudo_style_with_shadow_index, compute_style_with_index,
};
use mango_css::parser::Stylesheet;
use mango_css::values::Display;
use mango_css::{Origin, RuleIndex};
use mango_html::dom::{Document, NodeData, NodeId};

use super::counters::CounterContext;
use super::extract::{
    ShadowContext, compute_slot_assignments, extract_shadow_stylesheets, extract_style_elements,
    scan_all_shadow_roots, scan_and_register_global_svg_symbols, scan_and_register_image_maps,
};
use super::node::StyledNode;
use super::pseudo::{collapse_whitespace, create_pseudo_styled_node};
use super::sharing::{StyleSharingCache, derive_text_computed_style};

/// Builds the styled tree from a DOM [`Document`], applying both external author
/// stylesheets and any inline `<style>` sheets found in the document.
pub fn build_style_tree(doc: &Document, author_styles: &[&Stylesheet]) -> Option<StyledNode> {
    build_style_tree_with_size(doc, author_styles, 1280.0, 900.0)
}

/// Builds the styled tree from a DOM [`Document`] with explicit viewport width and height
/// for accurate media query matching.
pub fn build_style_tree_with_size(
    doc: &Document,
    author_styles: &[&Stylesheet],
    viewport_width: f32,
    viewport_height: f32,
) -> Option<StyledNode> {
    let mut env = mango_css::current_media_environment();
    env.viewport_width = viewport_width;
    env.viewport_height = viewport_height;
    build_style_tree_with_env(doc, author_styles, &env)
}

/// Builds the styled tree from a DOM [`Document`] with an explicit [`MediaEnvironment`].
pub fn build_style_tree_with_env(
    doc: &Document,
    author_styles: &[&Stylesheet],
    env: &mango_css::MediaEnvironment,
) -> Option<StyledNode> {
    mango_css::set_current_viewport(env.viewport_width, env.viewport_height);
    // 0. Pre-register all global SVG symbols and HTML image maps
    scan_and_register_global_svg_symbols(doc);
    scan_and_register_image_maps(doc);

    // 1. Extract any embedded <style> tags from the document
    let embedded_sheets = extract_style_elements(doc);
    let mut all_author_sheets: Vec<&Stylesheet> = Vec::new();
    all_author_sheets.extend(author_styles);
    for sheet in &embedded_sheets {
        all_author_sheets.push(sheet);
    }

    // 2. Build RuleIndex ONCE for all author stylesheets
    let mut order = 1000;
    let author_index = RuleIndex::from_stylesheets_with_env(
        &all_author_sheets,
        Origin::Author,
        &mut order,
        env.clone(),
    );

    build_style_tree_with_author_index(doc, &author_index, env)
}

/// Builds a styled tree using a page-level author index that was constructed
/// once and retained by the caller. Embedded styles are still extracted here
/// because DOM mutations can add/remove `<style>` elements; the expensive
/// external stylesheet index is supplied by the page cache.
pub fn build_style_tree_with_cached_index(
    doc: &Document,
    author_index: &RuleIndex<'_>,
    env: &mango_css::MediaEnvironment,
) -> Option<StyledNode> {
    mango_css::set_current_viewport(env.viewport_width, env.viewport_height);
    scan_and_register_global_svg_symbols(doc);
    scan_and_register_image_maps(doc);
    build_style_tree_with_author_index(doc, author_index, env)
}

fn build_style_tree_with_author_index(
    doc: &Document,
    author_index: &RuleIndex<'_>,
    env: &mango_css::MediaEnvironment,
) -> Option<StyledNode> {
    // 2.5 Extract stylesheets and build RuleIndexes for all shadow roots
    let all_shadow_roots = scan_all_shadow_roots(doc);
    let mut shadow_sheets: HashMap<NodeId, Vec<Stylesheet>> = HashMap::new();
    for &sr_id in all_shadow_roots.keys() {
        shadow_sheets.insert(sr_id, extract_shadow_stylesheets(doc, sr_id));
    }
    let mut shadow_indexes: HashMap<NodeId, RuleIndex> = HashMap::new();
    for (&sr_id, sheets) in &shadow_sheets {
        let refs: Vec<&Stylesheet> = sheets.iter().collect();
        let mut sr_order = 1000;
        let idx =
            RuleIndex::from_stylesheets_with_env(&refs, Origin::Shadow, &mut sr_order, env.clone());
        shadow_indexes.insert(sr_id, idx);
    }

    // 3. Recursively build style tree from root
    let mut counter_ctx = CounterContext::new();
    let mut sharing_cache = StyleSharingCache::new(author_index);
    let mut visited = HashSet::new();
    let mut ancestor_filter = mango_css::AncestorFilter::new();
    build_styled_node(
        doc,
        doc.root(),
        author_index,
        &shadow_indexes,
        None,
        None,
        &mut counter_ctx,
        &mut sharing_cache,
        &mut ancestor_filter,
        &mut visited,
        0,
    )
}

pub fn is_node_inline(
    doc: &Document,
    node_id: NodeId,
    rule_index: &RuleIndex,
    parent_style: Option<&ComputedStyle>,
) -> bool {
    is_node_inline_cached(doc, node_id, rule_index, parent_style, None)
}

pub fn is_node_inline_cached(
    doc: &Document,
    node_id: NodeId,
    rule_index: &RuleIndex,
    parent_style: Option<&ComputedStyle>,
    sharing_cache: Option<&mut StyleSharingCache<'_>>,
) -> bool {
    let Some(node) = doc.get(node_id) else {
        return false;
    };
    match &node.data {
        NodeData::Element(el) => {
            if el.get_attribute("hidden").is_some()
                || el.tag_name.eq_ignore_ascii_case("template")
                || el.tag_name.eq_ignore_ascii_case("noscript")
                || el.tag_name.eq_ignore_ascii_case("head")
                || el.tag_name.eq_ignore_ascii_case("style")
                || el.tag_name.eq_ignore_ascii_case("script")
                || el.tag_name.eq_ignore_ascii_case("link")
                || el.tag_name.eq_ignore_ascii_case("meta")
            {
                return false;
            }
            let style = if let Some(cache) = sharing_cache.as_ref()
                && let Some(cached) = cache.get_node_style(node_id)
            {
                cached
            } else {
                Arc::new(compute_style_with_index(
                    node_id,
                    doc,
                    rule_index,
                    parent_style,
                ))
            };
            if matches!(
                style.position,
                mango_css::values::Position::Absolute | mango_css::values::Position::Fixed
            ) {
                return true;
            }
            style.display.is_inline_level()
        }
        NodeData::Text(t) => !t.chars().all(|c| c.is_ascii_whitespace()),
        _ => false,
    }
}

pub fn build_styled_node<'a>(
    doc: &Document,
    node_id: NodeId,
    author_index: &'a RuleIndex<'a>,
    shadow_indexes: &'a HashMap<NodeId, RuleIndex<'a>>,
    shadow_ctx: Option<&ShadowContext<'a>>,
    parent_style: Option<&Arc<ComputedStyle>>,
    counter_ctx: &mut CounterContext,
    sharing_cache: &mut StyleSharingCache<'a>,
    ancestor_filter: &mut mango_css::AncestorFilter,
    visited: &mut HashSet<NodeId>,
    depth: usize,
) -> Option<StyledNode> {
    if depth >= mango_html::dom::MAX_DOM_DEPTH || !visited.insert(node_id) {
        return None;
    }
    let node = doc.get(node_id)?;

    match &node.data {
        NodeData::Document => {
            // Find the <html> child element
            for child in doc.children(node_id) {
                if let NodeData::Element(el) = &child.data
                    && el.tag_name.eq_ignore_ascii_case("html")
                {
                    return build_styled_node(
                        doc,
                        child.id,
                        author_index,
                        shadow_indexes,
                        shadow_ctx,
                        parent_style,
                        counter_ctx,
                        sharing_cache,
                        ancestor_filter,
                        visited,
                        depth + 1,
                    );
                }
            }
            // Fallback: search for any element child
            for child in doc.children(node_id) {
                if matches!(child.data, NodeData::Element(_)) {
                    return build_styled_node(
                        doc,
                        child.id,
                        author_index,
                        shadow_indexes,
                        shadow_ctx,
                        parent_style,
                        counter_ctx,
                        sharing_cache,
                        ancestor_filter,
                        visited,
                        depth + 1,
                    );
                }
            }
            None
        }

        NodeData::Element(el) => {
            if el.get_attribute("hidden").is_some() {
                return None;
            }

            // HTML5 Details disclosure: non-summary children of closed details are suppressed.
            // Under HTML §4.11.1, only the first <summary> child represents the disclosure summary;
            // any subsequent <summary> elements are normal children and suppressed when closed.
            if let Some(parent_id) = node.parent
                && let Some(parent_node) = doc.get(parent_id)
                && let NodeData::Element(parent_elem) = &parent_node.data
                && parent_elem.tag_name.eq_ignore_ascii_case("details")
                && parent_elem.get_attribute("open").is_none()
            {
                let is_first_summary = el.tag_name.eq_ignore_ascii_case("summary")
                    && doc.children(parent_id).find(|c| {
                        matches!(&c.data, NodeData::Element(e) if e.tag_name.eq_ignore_ascii_case("summary"))
                    }).map(|c| c.id) == Some(node_id);
                if !is_first_summary {
                    return None;
                }
            }

            // Under WHATWG HTML §4.12.2, when scripting is enabled in the browsing
            // context, <noscript> and <template> elements must never be rendered.
            if el.tag_name.eq_ignore_ascii_case("template")
                || el.tag_name.eq_ignore_ascii_case("noscript")
            {
                return None;
            }

            let effective_index = if let Some(ctx) = shadow_ctx {
                ctx.rule_index
            } else {
                author_index
            };

            let host_shadow_index = el
                .shadow_root
                .and_then(|sr_id| shadow_indexes.get(&sr_id))
                .or_else(|| {
                    node.parent.and_then(|pid| doc.get(pid)).and_then(|pn| {
                        if let NodeData::Element(pe) = &pn.data {
                            pe.shadow_root.and_then(|sr_id| shadow_indexes.get(&sr_id))
                        } else {
                            None
                        }
                    })
                });

            let mut part_indexes: smallvec::SmallVec<[&RuleIndex; 2]> = smallvec::SmallVec::new();
            if shadow_ctx.is_some() {
                let mut curr_node = Some(node_id);
                while let Some(curr) = curr_node {
                    if let Some(sr_id) = doc.get_enclosing_shadow_root(curr) {
                        if let Some(host) = doc.get_host_for_shadow_root(sr_id) {
                            if let Some(sr_parent) = doc.get_enclosing_shadow_root(host) {
                                if let Some(idx) = shadow_indexes.get(&sr_parent) {
                                    part_indexes.push(idx);
                                }
                            }
                            curr_node = Some(host);
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                part_indexes.push(author_index);
            }

            let key_opt = if shadow_ctx.is_none() && host_shadow_index.is_none() {
                sharing_cache.make_element_key(doc, node_id, el, parent_style)
            } else {
                None
            };

            let style = if let Some(cached) = sharing_cache.get_node_style(node_id) {
                cached
            } else if let Some(ref key) = key_opt
                && let Some(cached) = sharing_cache.get_element_style(key)
            {
                sharing_cache.insert_node_style(node_id, Arc::clone(&cached));
                cached
            } else {
                let computed = Arc::new(mango_css::compute_style_with_filter(
                    node_id,
                    doc,
                    effective_index,
                    host_shadow_index,
                    &part_indexes,
                    parent_style.map(|s| s.as_ref()),
                    Some(ancestor_filter),
                ));
                if let Some(key) = key_opt {
                    sharing_cache.insert_element_style(key, Arc::clone(&computed));
                }
                sharing_cache.insert_node_style(node_id, Arc::clone(&computed));
                computed
            };
            if node_id.raw() == 2 && style.custom_properties.len() > 1000 {
                log::debug!(
                    "[STYLE VARS] root entries={} local_entries={} property_registrations={}",
                    style.custom_properties.len(),
                    style.local_custom_properties.len(),
                    effective_index.property_rules.len()
                );
            }
            if style.display == Display::None {
                return None;
            }

            // Track counter resets and increments on this element
            let mut created_counters: smallvec::SmallVec<[&str; 2]> = smallvec::SmallVec::new();
            for action in style.counter_reset() {
                counter_ctx.reset(&action.name, action.value);
                created_counters.push(&action.name);
            }
            for action in style.counter_increment() {
                counter_ctx.increment(&action.name, action.value);
            }

            // Layout effective children according to Shadow DOM V1 tree projection
            let active_ctx = if let Some(sr_id) = el.shadow_root {
                let slot_assignments = compute_slot_assignments(doc, node_id, sr_id);
                let sr_rule_index = shadow_indexes.get(&sr_id).unwrap_or(author_index);
                Some(ShadowContext {
                    shadow_root: sr_id,
                    host_id: node_id,
                    rule_index: sr_rule_index,
                    slot_assignments,
                })
            } else {
                None
            };

            let effective_parent = if let Some(ref act_ctx) = active_ctx {
                act_ctx.shadow_root
            } else {
                node_id
            };

            let current_ctx = active_ctx.as_ref().or(shadow_ctx);

            let first_child_id = doc.get(effective_parent).and_then(|n| n.first_child);
            let child_cap = if let Some(c1) = first_child_id {
                if let Some(c2) = doc.get(c1).and_then(|n| n.next_sibling) {
                    if let Some(c3) = doc.get(c2).and_then(|n| n.next_sibling) {
                        if doc.get(c3).and_then(|n| n.next_sibling).is_some() {
                            4
                        } else {
                            3
                        }
                    } else {
                        2
                    }
                } else {
                    1
                }
            } else {
                0
            };
            let mut styled_children = Vec::with_capacity(child_cap);

            // Synthesize ::before pseudo-element if declared with content
            if effective_index.has_pseudo_rules("before")
                || host_shadow_index.is_some_and(|si| si.has_pseudo_rules("before"))
            {
                if let Some(before_style) = compute_pseudo_style_with_shadow_index(
                    node_id,
                    doc,
                    effective_index,
                    host_shadow_index,
                    &style,
                    "before",
                ) {
                    if before_style.display != Display::None
                        && (before_style.content().is_some()
                            || before_style
                                .content_items()
                                .as_ref()
                                .is_some_and(|items| !items.is_empty()))
                    {
                        for action in before_style.counter_reset() {
                            counter_ctx.reset(&action.name, action.value);
                        }
                        for action in before_style.counter_increment() {
                            counter_ctx.increment(&action.name, action.value);
                        }
                        if let Some(pseudo_node) =
                            create_pseudo_styled_node(node_id, doc, before_style, counter_ctx)
                        {
                            styled_children.push(pseudo_node);
                        }
                    }
                }
            }

            ancestor_filter.push(doc, node_id);
            let mut curr_child = doc.get(effective_parent).and_then(|n| n.first_child);
            while let Some(child_id) = curr_child {
                let next_sibling = doc.get(child_id).and_then(|n| n.next_sibling);
                let is_slot = doc.get(child_id).is_some_and(|n| {
                    if let NodeData::Element(e) = &n.data {
                        e.tag_name.eq_ignore_ascii_case("slot")
                    } else {
                        false
                    }
                });

                if is_slot {
                    if let Some(ctx) = current_ctx
                        && let Some(assigned) = ctx.slot_assignments.get(&child_id)
                        && !assigned.is_empty()
                    {
                        for &assigned_id in assigned {
                            if let Some(styled_child) = build_styled_node(
                                doc,
                                assigned_id,
                                author_index,
                                shadow_indexes,
                                shadow_ctx,
                                Some(&style),
                                counter_ctx,
                                sharing_cache,
                                ancestor_filter,
                                visited,
                                depth + 1,
                            ) {
                                styled_children.push(styled_child);
                            }
                        }
                    } else {
                        // Slot fallback content
                        let mut fallback_child = doc.get(child_id).and_then(|n| n.first_child);
                        while let Some(fallback_id) = fallback_child {
                            let next_fallback = doc.get(fallback_id).and_then(|n| n.next_sibling);
                            if let Some(styled_child) = build_styled_node(
                                doc,
                                fallback_id,
                                author_index,
                                shadow_indexes,
                                current_ctx,
                                Some(&style),
                                counter_ctx,
                                sharing_cache,
                                ancestor_filter,
                                visited,
                                depth + 1,
                            ) {
                                styled_children.push(styled_child);
                            }
                            fallback_child = next_fallback;
                        }
                    }
                } else if let Some(styled_child) = build_styled_node(
                    doc,
                    child_id,
                    author_index,
                    shadow_indexes,
                    current_ctx,
                    Some(&style),
                    counter_ctx,
                    sharing_cache,
                    ancestor_filter,
                    visited,
                    depth + 1,
                ) {
                    styled_children.push(styled_child);
                }
                curr_child = next_sibling;
            }
            ancestor_filter.pop(doc, node_id);

            // Synthesize ::after pseudo-element if declared with content
            if effective_index.has_pseudo_rules("after")
                || host_shadow_index.is_some_and(|si| si.has_pseudo_rules("after"))
            {
                if let Some(after_style) = compute_pseudo_style_with_shadow_index(
                    node_id,
                    doc,
                    effective_index,
                    host_shadow_index,
                    &style,
                    "after",
                ) {
                    if after_style.display != Display::None
                        && (after_style.content().is_some()
                            || after_style
                                .content_items()
                                .as_ref()
                                .is_some_and(|items| !items.is_empty()))
                    {
                        for action in after_style.counter_reset() {
                            counter_ctx.reset(&action.name, action.value);
                        }
                        for action in after_style.counter_increment() {
                            counter_ctx.increment(&action.name, action.value);
                        }
                        if let Some(pseudo_node) =
                            create_pseudo_styled_node(node_id, doc, after_style, counter_ctx)
                        {
                            styled_children.push(pseudo_node);
                        }
                    }
                }
            }

            let mut styled_node = StyledNode::new(Some(node_id), style.clone());
            // Capture tag name and attributes for downstream use (e.g. <img> detection)
            if let NodeData::Element(el) = &node.data {
                styled_node.tag_name = Some(el.tag_name.clone());
                styled_node.canvas_key = doc.canvas_key(node_id);
                if !el.attributes.is_empty() {
                    styled_node.attributes = CompactAttributes::from_slice(&el.attributes);
                }

                decorate_element_pseudos(
                    node_id,
                    doc,
                    effective_index,
                    host_shadow_index,
                    el,
                    &styled_node.style,
                    &mut styled_node.attributes,
                );

                // Capture details disclosure state for summary elements
                if el.tag_name.eq_ignore_ascii_case("summary")
                    && let Some(parent_id) = node.parent
                    && let Some(parent_node) = doc.get(parent_id)
                    && let NodeData::Element(parent_elem) = &parent_node.data
                    && parent_elem.tag_name.eq_ignore_ascii_case("details")
                {
                    let is_open = parent_elem.get_attribute("open").is_some();
                    styled_node.attributes.push((
                        Atom::from("_mango_details_open"),
                        if is_open {
                            "true".to_string()
                        } else {
                            "false".to_string()
                        },
                    ));
                }

                // Capture parent <picture> <source> elements for responsive image resolution
                if el.tag_name.eq_ignore_ascii_case("img")
                    && let Some(parent_id) = node.parent
                    && let Some(parent_node) = doc.get(parent_id)
                    && let NodeData::Element(parent_elem) = &parent_node.data
                    && parent_elem.tag_name.eq_ignore_ascii_case("picture")
                {
                    let mut sources_data = Vec::new();
                    for sib in doc.children(parent_id) {
                        if let NodeData::Element(sib_el) = &sib.data
                            && sib_el.tag_name.eq_ignore_ascii_case("source")
                        {
                            let srcset = sib_el.get_attribute("srcset").unwrap_or("").to_string();
                            let media = sib_el.get_attribute("media").unwrap_or("").to_string();
                            let mime = sib_el.get_attribute("type").unwrap_or("").to_string();
                            sources_data.push(format!("{srcset}\t{media}\t{mime}"));
                        }
                    }
                    if !sources_data.is_empty() {
                        styled_node.attributes.push((
                            Atom::from("_mango_picture_sources"),
                            sources_data.join("\n"),
                        ));
                    }
                }
            }
            styled_node.children = styled_children;
            for name in created_counters {
                counter_ctx.pop(name);
            }
            Some(styled_node)
        }

        NodeData::Text(raw_text) => {
            let parent_ws = parent_style
                .map(|s| s.white_space)
                .unwrap_or(mango_css::values::WhiteSpace::Normal);
            let preserves_all_ws = matches!(
                parent_ws,
                mango_css::values::WhiteSpace::Pre
                    | mango_css::values::WhiteSpace::PreWrap
                    | mango_css::values::WhiteSpace::BreakSpaces
            );
            let text_to_use: std::borrow::Cow<'_, str> = if preserves_all_ws {
                std::borrow::Cow::Borrowed(raw_text)
            } else if parent_ws == mango_css::values::WhiteSpace::PreLine {
                let mut res = String::new();
                for (idx, line) in raw_text.split('\n').enumerate() {
                    if idx > 0 {
                        res.push('\n');
                    }
                    res.push_str(&collapse_whitespace(line));
                }
                std::borrow::Cow::Owned(res)
            } else {
                collapse_whitespace(raw_text)
            };

            // In CSS, only ASCII whitespace (' ', '\t', '\n', '\r') collapses.
            // Non-breaking spaces (&nbsp; / U+00A0) and other Unicode spaces are content and must be preserved.
            let is_whitespace_only = text_to_use.chars().all(|c| c.is_ascii_whitespace());
            if !preserves_all_ws && is_whitespace_only {
                let parent_display = parent_style.map(|s| s.display);
                let is_non_inline_container = matches!(
                    parent_display,
                    Some(
                        Display::Flex
                            | Display::InlineFlex
                            | Display::Grid
                            | Display::InlineGrid
                            | Display::GridLanes
                            | Display::InlineGridLanes
                            | Display::Table
                            | Display::TableRow
                            | Display::TableRowGroup
                            | Display::TableHeaderGroup
                            | Display::TableFooterGroup
                    )
                );
                let should_keep = if text_to_use.is_empty() || is_non_inline_container {
                    false
                } else if parent_style
                    .map(|s| s.display == Display::Inline)
                    .unwrap_or(false)
                {
                    true
                } else if node.parent.is_some() {
                    let mut prev_curr = node.prev_sibling;
                    let mut has_preceding_whitespace = false;
                    let mut prev_meaningful = None;
                    while let Some(sid) = prev_curr {
                        if let Some(s) = doc.get(sid) {
                            match &s.data {
                                NodeData::Comment(_) => {}
                                NodeData::Text(t) => {
                                    if t.chars().all(|c| c.is_ascii_whitespace()) {
                                        has_preceding_whitespace = true;
                                    } else {
                                        prev_meaningful = Some(sid);
                                        break;
                                    }
                                }
                                NodeData::Element(el) => {
                                    if el.get_attribute("hidden").is_none()
                                        && !el.tag_name.eq_ignore_ascii_case("template")
                                        && !el.tag_name.eq_ignore_ascii_case("head")
                                        && !el.tag_name.eq_ignore_ascii_case("style")
                                        && !el.tag_name.eq_ignore_ascii_case("script")
                                        && !el.tag_name.eq_ignore_ascii_case("link")
                                        && !el.tag_name.eq_ignore_ascii_case("meta")
                                    {
                                        prev_meaningful = Some(sid);
                                        break;
                                    }
                                }
                                _ => {
                                    prev_meaningful = Some(sid);
                                    break;
                                }
                            }
                            prev_curr = s.prev_sibling;
                        } else {
                            break;
                        }
                    }

                    if has_preceding_whitespace {
                        false
                    } else {
                        let mut next_curr = node.next_sibling;
                        let mut next_meaningful = None;
                        while let Some(sid) = next_curr {
                            if let Some(s) = doc.get(sid) {
                                match &s.data {
                                    NodeData::Comment(_) => {}
                                    NodeData::Text(t) => {
                                        if !t.chars().all(|c| c.is_ascii_whitespace()) {
                                            next_meaningful = Some(sid);
                                            break;
                                        }
                                    }
                                    NodeData::Element(el) => {
                                        if el.get_attribute("hidden").is_none()
                                            && !el.tag_name.eq_ignore_ascii_case("template")
                                            && !el.tag_name.eq_ignore_ascii_case("head")
                                            && !el.tag_name.eq_ignore_ascii_case("style")
                                            && !el.tag_name.eq_ignore_ascii_case("script")
                                            && !el.tag_name.eq_ignore_ascii_case("link")
                                            && !el.tag_name.eq_ignore_ascii_case("meta")
                                        {
                                            next_meaningful = Some(sid);
                                            break;
                                        }
                                    }
                                    _ => {
                                        next_meaningful = Some(sid);
                                        break;
                                    }
                                }
                                next_curr = s.next_sibling;
                            } else {
                                break;
                            }
                        }

                        let effective_index = if let Some(ctx) = shadow_ctx {
                            ctx.rule_index
                        } else {
                            author_index
                        };
                        let parent_style_ref = parent_style.map(|s| s.as_ref());
                        let prev_inline = prev_meaningful.is_some_and(|sid| {
                            is_node_inline_cached(
                                doc,
                                sid,
                                effective_index,
                                parent_style_ref,
                                Some(sharing_cache),
                            )
                        });
                        let next_inline = next_meaningful.is_some_and(|sid| {
                            is_node_inline_cached(
                                doc,
                                sid,
                                effective_index,
                                parent_style_ref,
                                Some(sharing_cache),
                            )
                        });
                        prev_inline && next_inline
                    }
                } else {
                    false
                };

                if !should_keep {
                    return None;
                }
            }

            // Inherit parent style, forced to inline display
            let parent_style_ref = parent_style.map(|s| s.as_ref());
            let style = sharing_cache.get_or_compute_text_style(parent_style, || {
                derive_text_computed_style(parent_style_ref)
            });

            Some(StyledNode::with_text(
                Some(node_id),
                style,
                Atom::from(text_to_use.as_ref()),
            ))
        }

        NodeData::DocumentType { .. } | NodeData::Comment(_) | NodeData::DocumentFragment => None,
    }
}

#[inline(never)]
fn decorate_element_pseudos(
    node_id: NodeId,
    doc: &Document,
    effective_index: &RuleIndex,
    host_shadow_index: Option<&RuleIndex>,
    el: &mango_html::dom::ElementData,
    style: &ComputedStyle,
    attributes: &mut CompactAttributes,
) {
    // Capture ::placeholder styling for form inputs
    if (el.tag_name.eq_ignore_ascii_case("input") || el.tag_name.eq_ignore_ascii_case("textarea"))
        && (effective_index.has_pseudo_rules("placeholder")
            || host_shadow_index.is_some_and(|si| si.has_pseudo_rules("placeholder")))
    {
        if let Some(ph_style) = compute_pseudo_style_with_shadow_index(
            node_id,
            doc,
            effective_index,
            host_shadow_index,
            style,
            "placeholder",
        ) {
            let effective_alpha = ((ph_style.color.a as f32) * ph_style.opacity)
                .round()
                .clamp(0.0, 255.0) as u8;
            attributes.push((
                Atom::from("_mango_placeholder_color"),
                format!(
                    "rgba({},{},{},{})",
                    ph_style.color.r, ph_style.color.g, ph_style.color.b, effective_alpha
                ),
            ));
            attributes.push((
                Atom::from("_mango_placeholder_opacity"),
                ph_style.opacity.to_string(),
            ));
        }
    }

    // Capture ::marker styling for list items
    if (el.tag_name.eq_ignore_ascii_case("li") || style.display == Display::ListItem)
        && (effective_index.has_pseudo_rules("marker")
            || host_shadow_index.is_some_and(|si| si.has_pseudo_rules("marker")))
    {
        if let Some(m_style) = compute_pseudo_style_with_shadow_index(
            node_id,
            doc,
            effective_index,
            host_shadow_index,
            style,
            "marker",
        ) {
            attributes.push((
                Atom::from("_mango_marker_color"),
                format!(
                    "rgba({},{},{},{})",
                    m_style.color.r, m_style.color.g, m_style.color.b, m_style.color.a
                ),
            ));
            if let Some(c) = m_style.content() {
                attributes.push((Atom::from("_mango_marker_content"), c.to_string()));
            }
        }
    }

    // Capture ::backdrop styling for dialog and popover elements
    if (el.tag_name.eq_ignore_ascii_case("dialog") || el.get_attribute("popover").is_some())
        && (effective_index.has_pseudo_rules("backdrop")
            || host_shadow_index.is_some_and(|si| si.has_pseudo_rules("backdrop")))
    {
        if let Some(bd_style) = compute_pseudo_style_with_shadow_index(
            node_id,
            doc,
            effective_index,
            host_shadow_index,
            style,
            "backdrop",
        ) {
            attributes.push((
                Atom::from("_mango_backdrop_bg"),
                format!(
                    "rgba({},{},{},{})",
                    bd_style.background_color.r,
                    bd_style.background_color.g,
                    bd_style.background_color.b,
                    bd_style.background_color.a
                ),
            ));
            attributes.push((
                Atom::from("_mango_backdrop_visibility"),
                format!("{:?}", bd_style.visibility),
            ));
        }
    }
}
