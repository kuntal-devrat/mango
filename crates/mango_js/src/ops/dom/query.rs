use crate::op_compat::OpState;
use mango_html::dom::{NodeData, node_id_from_js, node_id_to_js};

use crate::dom_bindings::{
    DomDirtyFlag, LayoutBounds, LayoutCallback, SharedDocument, collect_elements_by_kind,
};

// ── DOM Query Ops ────────────────────────────────────────────────────────────

pub fn op_mango_get_element_by_id(state: &mut OpState, id: String) -> u32 {
    if id.is_empty() {
        return 0;
    }
    let Some(doc) = state.try_borrow::<SharedDocument>() else {
        return 0;
    };
    let d = doc.borrow();
    d.get_element_by_id(&id).map(node_id_to_js).unwrap_or(0)
}

pub fn op_mango_query_selector(
    state: &mut OpState,
    root_id: u32,
    selector: String,
) -> i32 {
    let Some(doc) = state.try_borrow::<SharedDocument>() else {
        return 0;
    };
    let d = doc.borrow();
    let root = if root_id == 0 {
        d.root()
    } else {
        node_id_from_js(root_id)
    };
    let Ok(list) = mango_css::selectors::servo::parse_selector_list_non_relative(&selector) else {
        return -1;
    };
    mango_css::selectors::set_current_scope_root(Some(root));
    let host = d.get_host_for_shadow_root(root);
    mango_css::selectors::set_current_host_element(host);
    let found = mango_css::selectors::servo::find_first_matching_element_servo(&d, root, &list);
    mango_css::selectors::set_current_host_element(None);
    mango_css::selectors::set_current_scope_root(None);
    found.map(|id| node_id_to_js(id) as i32).unwrap_or(0)
}

pub fn op_mango_query_selector_all(
    state: &mut OpState,
    root_id: u32,
    selector: String,
) -> Option<Vec<u32>> {
    let Some(doc) = state.try_borrow::<SharedDocument>() else {
        return Some(Vec::new());
    };
    let d = doc.borrow();
    let root = if root_id == 0 {
        d.root()
    } else {
        node_id_from_js(root_id)
    };
    let Ok(list) = mango_css::selectors::servo::parse_selector_list_non_relative(&selector) else {
        return None;
    };
    mango_css::selectors::set_current_scope_root(Some(root));
    let host = d.get_host_for_shadow_root(root);
    mango_css::selectors::set_current_host_element(host);
    let mut out = Vec::new();
    mango_css::selectors::servo::collect_matching_elements_servo(&d, root, &list, &mut out);
    mango_css::selectors::set_current_host_element(None);
    mango_css::selectors::set_current_scope_root(None);
    Some(out.into_iter().map(node_id_to_js).collect())
}

pub fn op_mango_get_document_elements(state: &mut OpState, tag: String) -> Vec<u32> {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return Vec::new(),
    };
    let d = doc.borrow();
    let mut out = Vec::new();
    collect_elements_by_kind(&d, d.root(), &tag, &mut out);
    out.into_iter().map(node_id_to_js).collect()
}

pub fn op_mango_element_matches(
    state: &mut OpState,
    node_id: u32,
    selector: String,
) -> i32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return 0,
    };
    let d = doc.borrow();
    let nid = node_id_from_js(node_id);
    let Ok(list) = mango_css::selectors::servo::parse_selector_list_non_relative(&selector) else {
        return -1;
    };
    if mango_css::selectors::servo::matches_selector_list_servo(&list, nid, &d) {
        1
    } else {
        0
    }
}

pub fn op_mango_element_closest(
    state: &mut OpState,
    node_id: u32,
    selector: String,
) -> i32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return 0,
    };
    let d = doc.borrow();
    let Ok(list) = mango_css::selectors::servo::parse_selector_list_non_relative(&selector) else {
        return -1;
    };
    let context_node = node_id_from_js(node_id);
    mango_css::selectors::set_current_scope_root(Some(context_node));
    let mut curr = Some(context_node);
    let mut matched_id = 0;
    while let Some(id) = curr {
        if matches!(d.get(id).map(|n| &n.data), Some(NodeData::Element(_)))
            && mango_css::selectors::servo::matches_selector_list_servo(&list, id, &d)
        {
            matched_id = node_id_to_js(id) as i32;
            break;
        }
        curr = d.get(id).and_then(|n| n.parent);
    }
    mango_css::selectors::set_current_scope_root(None);
    matched_id
}

// ── Layout Measurement Ops ───────────────────────────────────────────────────

/// Ensures layout geometry is up-to-date if DOM mutations marked the tree dirty.
pub fn ensure_layout_up_to_date(state: &OpState) {
    let is_dirty = state
        .try_borrow::<DomDirtyFlag>()
        .map(|d| *d.borrow())
        .unwrap_or(false);
    if !is_dirty {
        return;
    }
    if let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
    let Some(doc) = state.try_borrow::<SharedDocument>() else {
        return;
    };
    let (sx, sy) = state
        .try_borrow::<crate::dom_bindings::ViewportScroll>()
        .map(|v| *v.borrow())
        .unwrap_or((0.0, 0.0));
    if let Some(cb_full_cell) = state.try_borrow::<crate::dom_bindings::LayoutFullCallback>()
        && let Some(ref cb_full) = *cb_full_cell.borrow()
    {
        let (new_bounds, new_margins, new_tracks, new_scroll_sizes) =
            cb_full(&doc.borrow(), sx, sy);
        if let Some(bounds) = state.try_borrow::<LayoutBounds>() {
            *bounds.borrow_mut() = new_bounds;
        }
        if let Some(margins) = state.try_borrow::<crate::dom_bindings::LayoutMargins>() {
            *margins.borrow_mut() = new_margins;
        }
        if let Some(tracks) = state.try_borrow::<crate::dom_bindings::LayoutGridTracks>() {
            *tracks.borrow_mut() = new_tracks;
        }
        if let Some(scrolls) = state.try_borrow::<crate::dom_bindings::LayoutScrollSizes>() {
            *scrolls.borrow_mut() = new_scroll_sizes;
        }
        if let Some(host_flag) = state.try_borrow::<crate::dom_bindings::HostRelayoutFlag>() {
            *host_flag.borrow_mut() = true;
        }
        if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
            *dirty.borrow_mut() = false;
        }
        return;
    }
    if let Some(cb_m_cell) = state.try_borrow::<crate::dom_bindings::LayoutWithMarginsCallback>()
        && let Some(ref cb_m) = *cb_m_cell.borrow()
    {
        let (new_bounds, new_margins) = cb_m(&doc.borrow(), sx, sy);
        if let Some(bounds) = state.try_borrow::<LayoutBounds>() {
            *bounds.borrow_mut() = new_bounds;
        }
        if let Some(margins) = state.try_borrow::<crate::dom_bindings::LayoutMargins>() {
            *margins.borrow_mut() = new_margins;
        }
        if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
            *dirty.borrow_mut() = false;
        }
        return;
    }
    let Some(cb_cell) = state.try_borrow::<LayoutCallback>() else {
        if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
            *dirty.borrow_mut() = false;
        }
        return;
    };
    let cb_borrow = cb_cell.borrow();
    let Some(ref cb) = *cb_borrow else {
        if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
            *dirty.borrow_mut() = false;
        }
        return;
    };
    let new_bounds = cb(&doc.borrow(), sx, sy);
    drop(cb_borrow);
    if let Some(bounds) = state.try_borrow::<LayoutBounds>() {
        *bounds.borrow_mut() = new_bounds;
    }
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = false;
    }
}

pub fn op_mango_get_element_rect(state: &mut OpState, node_id: u32) -> Vec<f32> {
    ensure_layout_up_to_date(state);
    let nid = node_id_from_js(node_id);
    let raw = nid.raw();
    let has_layout_engine = state
        .try_borrow::<crate::dom_bindings::LayoutFullCallback>()
        .is_some_and(|c| c.borrow().is_some())
        || state
            .try_borrow::<crate::dom_bindings::LayoutWithMarginsCallback>()
            .is_some_and(|c| c.borrow().is_some())
        || state
            .try_borrow::<LayoutCallback>()
            .is_some_and(|c| c.borrow().is_some());
    if let Some(bounds) = state.try_borrow::<LayoutBounds>() {
        let b = bounds.borrow();
        if let Some(&rect) = b.get(&raw) {
            return vec![rect[0], rect[1], rect[2], rect[3], 1.0];
        }
        if has_layout_engine || !b.is_empty() {
            return vec![0.0, 0.0, 0.0, 0.0, 1.0];
        }
    }
    vec![0.0, 0.0, 0.0, 0.0, 0.0]
}

pub fn op_mango_get_element_scroll_size(state: &mut OpState, node_id: u32) -> Vec<f32> {
    ensure_layout_up_to_date(state);
    let nid = node_id_from_js(node_id);
    let raw = nid.raw();
    if let Some(scrolls) = state.try_borrow::<crate::dom_bindings::LayoutScrollSizes>()
        && let Some(&sz) = scrolls.borrow().get(&raw)
    {
        return sz.to_vec();
    }
    vec![-1.0, -1.0]
}

pub fn op_mango_element_from_point(state: &mut OpState, x: f32, y: f32) -> u32 {
    ensure_layout_up_to_date(state);
    let Some(doc) = state.try_borrow::<SharedDocument>() else {
        return 0;
    };
    let d = doc.borrow();

    // 1. Spec-compliant hit-testing against layout box tree (stacking contexts, flex order, z-index)
    if let Some(cb_cell) = state.try_borrow::<crate::dom_bindings::HitTestCallback>() {
        let cb_borrow = cb_cell.borrow();
        if let Some(ref cb) = *cb_borrow {
            if let Some(raw_id) = cb(&d, x, y) {
                if let Some(id) = d.node_id_at_raw(raw_id) {
                    return node_id_to_js(id);
                }
            }
            return 0;
        }
    }

    // 2. Fallback to bounding box geometry
    if let Some(bounds) = state.try_borrow::<LayoutBounds>() {
        let b = bounds.borrow();
        let mut best: Option<(u32, f32)> = None;
        for (&node_id, &[bx, by, bw, bh]) in b.iter() {
            if x >= bx && x <= bx + bw && y >= by && y <= by + bh {
                let area = bw * bh;
                if best.is_none_or(|(_, best_area)| area < best_area) {
                    best = Some((node_id, area));
                }
            }
        }
        if let Some((raw_id, _)) = best
            && let Some(id) = d.node_id_at_raw(raw_id)
        {
            return node_id_to_js(id);
        }
    }
    0
}

pub fn op_mango_elements_from_point(state: &mut OpState, x: f32, y: f32) -> Vec<u32> {
    ensure_layout_up_to_date(state);
    let Some(doc) = state.try_borrow::<SharedDocument>() else {
        return Vec::new();
    };
    let d = doc.borrow();
    let mut matches: Vec<(u32, f32)> = Vec::new();
    if let Some(bounds) = state.try_borrow::<LayoutBounds>() {
        let b = bounds.borrow();
        for (&node_id, &[bx, by, bw, bh]) in b.iter() {
            if x >= bx && x <= bx + bw && y >= by && y <= by + bh {
                let area = bw * bh;
                matches.push((node_id, area));
            }
        }
    }
    matches.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    matches
        .into_iter()
        .filter_map(|(raw_id, _)| d.node_id_at_raw(raw_id).map(node_id_to_js))
        .collect()
}

pub fn op_mango_set_focus_state(state: &mut OpState, node_id: u32, focused: bool) {
    let Some(doc_cell) = state.try_borrow::<SharedDocument>() else {
        return;
    };
    let doc = doc_cell.clone();
    let nid = node_id_from_js(node_id);
    {
        let mut d = doc.borrow_mut();
        if focused {
            let mut prev = Vec::new();
            let mut stack = vec![d.root()];
            while let Some(curr) = stack.pop() {
                if let Some(node) = d.get(curr)
                    && let NodeData::Element(el) = &node.data
                {
                    if curr != nid && el.get_attribute("data-mango-focused").is_some() {
                        prev.push(curr);
                    }
                    if let Some(sr) = el.shadow_root {
                        stack.push(sr);
                    }
                }
                for ch in d.children(curr) {
                    stack.push(ch.id);
                }
            }
            for old_id in prev {
                if let Some(node) = d.get_mut(old_id)
                    && let NodeData::Element(el) = &mut node.data
                {
                    el.attributes
                        .retain(|(k, _)| !k.eq_ignore_ascii_case("data-mango-focused"));
                }
                d.mark_dirty(old_id);
            }
        }
        if let Some(node) = d.get_mut(nid)
            && let NodeData::Element(el) = &mut node.data
        {
            if focused {
                if let Some((_, v)) = el
                    .attributes
                    .iter_mut()
                    .find(|(k, _)| k.eq_ignore_ascii_case("data-mango-focused"))
                {
                    *v = "true".to_string();
                } else {
                    el.attributes
                        .push(("data-mango-focused".into(), "true".to_string()));
                }
            } else {
                el.attributes
                    .retain(|(k, _)| !k.eq_ignore_ascii_case("data-mango-focused"));
            }
            d.mark_dirty(nid);
        }
    }
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_set_hover_state(state: &mut OpState, node_id: u32, hovered: bool) {
    let Some(doc_cell) = state.try_borrow::<SharedDocument>() else {
        return;
    };
    let doc = doc_cell.clone();
    let target = if hovered {
        Some(node_id_from_js(node_id))
    } else {
        None
    };
    let changed = doc.borrow_mut().set_hovered_node(target);
    if changed && let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_scroll_into_view(state: &mut OpState, node_id: u32, smooth: bool) {
    ensure_layout_up_to_date(state);
    let nid = node_id_from_js(node_id);
    let raw = nid.raw();
    let mut target_x = 0.0f32;
    let mut target_y = 0.0f32;
    if let Some(bounds) = state.try_borrow::<LayoutBounds>()
        && let Some(&rect) = bounds.borrow().get(&raw)
    {
        target_x = rect[0];
        target_y = rect[1];
    }
    if let Some(pending_scroll) = state.try_borrow::<crate::web_apis::SharedPendingScroll>() {
        *pending_scroll.borrow_mut() = Some(crate::web_apis::PendingScroll {
            target_node: Some(nid),
            x: target_x,
            y: target_y,
            smooth,
        });
    }
}

pub fn op_mango_scroll_to(state: &mut OpState, x: f32, y: f32, smooth: bool) {
    if let Some(vs) = state.try_borrow::<crate::dom_bindings::ViewportScroll>() {
        *vs.borrow_mut() = (x, y);
    }
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if let Some(pending_scroll) = state.try_borrow::<crate::web_apis::SharedPendingScroll>() {
        *pending_scroll.borrow_mut() = Some(crate::web_apis::PendingScroll {
            target_node: None,
            x,
            y,
            smooth,
        });
    }
}

pub fn op_mango_get_element_namespace(state: &mut OpState, node_id: u32) -> Option<String> {
    let doc = {
        let d = state.try_borrow::<SharedDocument>()?;
        d.clone()
    };
    let d = doc.borrow();
    let id = node_id_from_js(node_id);
    let node = d.get(id)?;
    if let NodeData::Element(el) = &node.data {
        el.namespace.as_ref().map(|a| a.to_string())
    } else {
        None
    }
}
