use crate::op_compat::OpState;
use mango_html::dom::{NodeData, NodeId, node_id_from_js, node_id_to_js};

use crate::dom_bindings::{
    DomDirtyFlag, SharedDocument, adopt_children, adopt_children_before, clone_subtree,
};

pub fn op_mango_create_element(state: &mut OpState, tag_name: String) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let mut d = doc.borrow_mut();
    node_id_to_js(d.create_element(&tag_name, Vec::new()))
}

pub fn op_mango_create_element_ns(
    state: &mut OpState,
    namespace: Option<String>,
    tag_name: String,
) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let mut d = doc.borrow_mut();
    let ns = namespace.as_deref().filter(|s| !s.is_empty());
    node_id_to_js(d.create_element_ns(ns, &tag_name, Vec::new()))
}

pub fn op_mango_create_text_node(state: &mut OpState, text: String) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let mut d = doc.borrow_mut();
    node_id_to_js(d.create_text(&text))
}

pub fn op_mango_create_comment(state: &mut OpState, comment: String) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let mut d = doc.borrow_mut();
    node_id_to_js(d.create_comment(&comment))
}

pub fn op_mango_create_fragment(state: &mut OpState) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let mut d = doc.borrow_mut();
    node_id_to_js(d.create_fragment())
}

pub fn op_mango_register_subframe_html(
    state: &mut OpState,
    url: String,
    html: String,
) {
    let mut changed = false;
    if let Some(doc) = state.try_borrow::<SharedDocument>() {
        let mut d = doc.borrow_mut();
        if d.get_subframe_html(&url) != Some(html.as_str()) {
            changed = true;
        }
        d.register_subframe_html(url, html);
    }
    if changed && let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_register_subframe_policy(
    state: &mut OpState,
    url: String,
    policy: Option<String>,
) {
    let mut changed = false;
    if let Some(doc) = state.try_borrow::<SharedDocument>() {
        let mut d = doc.borrow_mut();
        let clean = url.split(['?', '#']).next().unwrap_or(&url);
        let prev = d
            .subframe_policies
            .get(&url)
            .or_else(|| d.subframe_policies.get(clean));
        if prev != Some(&policy) {
            changed = true;
        }
        d.register_subframe_policy(url, policy);
    }
    if changed && let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_mark_dom_dirty(state: &mut OpState) {
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_attach_shadow(state: &mut OpState, node_id: u32, mode: String) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let mut d = doc.borrow_mut();
    if let Some(sr_id) = d.attach_shadow_with_options(node_id_from_js(node_id), &mode, false, false)
    {
        if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
            *dirty.borrow_mut() = true;
        }
        node_id_to_js(sr_id)
    } else {
        0
    }
}

pub fn op_mango_get_shadow_root(state: &mut OpState, node_id: u32) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let d = doc.borrow();
    d.get_shadow_root(node_id_from_js(node_id))
        .map(node_id_to_js)
        .unwrap_or(0)
}

pub fn op_mango_get_shadow_root_mode(state: &mut OpState, node_id: u32) -> String {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return String::new(),
    };
    let d = doc.borrow();
    d.get_shadow_root_mode(node_id_from_js(node_id))
        .unwrap_or("")
        .to_string()
}

pub fn op_mango_get_shadow_host(state: &mut OpState, node_id: u32) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let d = doc.borrow();
    let nid = node_id_from_js(node_id);
    d.get_enclosing_shadow_root(nid)
        .and_then(|sr_id| d.get_host_for_shadow_root(sr_id))
        .map(node_id_to_js)
        .unwrap_or(0)
}

pub fn op_mango_clone_node(state: &mut OpState, node_id: u32, deep: bool) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let mut d = doc.borrow_mut();
    clone_subtree(&mut d, node_id_from_js(node_id), deep)
        .map(node_id_to_js)
        .unwrap_or(0)
}

pub fn op_mango_append_child(state: &mut OpState, parent: u32, child: u32) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let style_changed = {
        let mut d = doc.borrow_mut();
        let prev_sv = d.style_version;
        d.append_child(node_id_from_js(parent), node_id_from_js(child));
        d.style_version != prev_sv
    };
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if style_changed && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
    child
}

pub fn op_mango_remove_child(state: &mut OpState, parent: u32, child: u32) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let child_id = node_id_from_js(child);
    let style_changed = {
        let mut doc_ref = doc.borrow_mut();
        if parent != 0 {
            let parent_id = node_id_from_js(parent);
            if doc_ref.get(child_id).and_then(|n| n.parent) != Some(parent_id) {
                return 0;
            }
        }
        let prev_sv = doc_ref.style_version;
        doc_ref.detach(child_id);
        doc_ref.style_version != prev_sv
    };
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if style_changed && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
    child
}

pub fn op_mango_insert_before(
    state: &mut OpState,
    parent: u32,
    new_child: u32,
    ref_child: u32,
) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let style_changed = {
        let mut d = doc.borrow_mut();
        let prev_sv = d.style_version;
        if ref_child > 0 {
            let _ = d.insert_before(
                node_id_from_js(parent),
                node_id_from_js(new_child),
                node_id_from_js(ref_child),
            );
        } else {
            d.append_child(node_id_from_js(parent), node_id_from_js(new_child));
        }
        d.style_version != prev_sv
    };
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if style_changed && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
    new_child
}

pub fn op_mango_move_before(
    state: &mut OpState,
    parent: u32,
    new_child: u32,
    ref_child: u32,
) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let style_changed = {
        let mut d = doc.borrow_mut();
        let prev_sv = d.style_version;
        let before = if ref_child > 0 {
            Some(node_id_from_js(ref_child))
        } else {
            None
        };
        if d.move_before(node_id_from_js(parent), node_id_from_js(new_child), before)
            .is_err()
        {
            return 0;
        }
        d.style_version != prev_sv
    };
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if style_changed && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
    new_child
}

pub fn op_mango_replace_child(
    state: &mut OpState,
    parent: u32,
    new_child: u32,
    old_child: u32,
) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return 0,
    };
    let mut d = doc.borrow_mut();
    let prev_sv = d.style_version;
    let res = d.replace_child(
        node_id_from_js(parent),
        node_id_from_js(new_child),
        node_id_from_js(old_child),
    );
    match res {
        Ok(ret) => {
            let style_changed = d.style_version != prev_sv;
            drop(d);
            if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
                *dirty.borrow_mut() = true;
            }
            if style_changed
                && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>()
            {
                *cs.borrow_mut() = None;
            }
            node_id_to_js(ret)
        }
        Err(_) => 0,
    }
}

pub fn op_mango_retain_js_wrapper(state: &mut OpState, node_id: u32) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    doc.borrow_mut().retain_js_wrapper(node_id_from_js(node_id));
}

pub fn op_mango_release_js_wrapper(state: &mut OpState, node_id: u32) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    let doc_id = doc.borrow().id();
    let freed = doc
        .borrow_mut()
        .release_js_wrapper(node_id_from_js(node_id));
    for id in freed {
        // Canvas backing stores are document-scoped. Remove them as soon as
        // the node is recycled; otherwise detached canvases retain their full
        // pixel buffers for the lifetime of the process.
        mango_canvas::remove_canvas((doc_id << 32) | u64::from(id.raw()));
    }
}

pub fn op_mango_get_text_content(state: &mut OpState, node_id: u32) -> String {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return String::new(),
    };
    let d = doc.borrow();
    d.text_content(node_id_from_js(node_id))
}

pub fn op_mango_set_text_content(state: &mut OpState, node_id: u32, text: String) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    let mut d = doc.borrow_mut();
    let nid = node_id_from_js(node_id);
    let prev_sv = d.style_version;
    let is_style = d.is_style_node(nid);
    let children: Vec<NodeId> = d.children(nid).map(|n| n.id).collect();
    for child in children {
        let _ = d.detach_and_recycle_if_unreferenced(child);
    }
    if !text.is_empty() {
        let text_node = d.create_text(&text);
        d.append_child(nid, text_node);
    }
    if is_style {
        d.style_version = d.style_version.wrapping_add(1);
    }
    let style_changed = d.style_version != prev_sv;
    drop(d);
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if style_changed && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
}

pub fn op_mango_get_inner_html(state: &mut OpState, node_id: u32) -> String {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return String::new(),
    };
    let d = doc.borrow();
    let target = node_id_from_js(node_id);
    let target_src = if let Some(NodeData::Element(el)) = d.get(target).map(|n| &n.data) {
        if el.tag_name.eq_ignore_ascii_case("template") {
            d.template_contents(target).unwrap_or(target)
        } else {
            target
        }
    } else {
        target
    };
    d.serialize_children(target_src)
}

pub fn op_mango_set_inner_html(state: &mut OpState, node_id: u32, html: String) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    let mut d = doc.borrow_mut();
    let prev_sv = d.style_version;
    let target = node_id_from_js(node_id);
    let (target_dest, context_tag, context_ns) =
        if let Some(NodeData::Element(el)) = d.get(target).map(|n| &n.data) {
            let tag = el.tag_name.to_string();
            let ns = el.namespace.as_deref().map(str::to_string);
            let dest = if el.tag_name.eq_ignore_ascii_case("template") {
                d.get_or_create_template_contents(target)
            } else {
                target
            };
            (dest, tag, ns)
        } else {
            (target, "body".to_string(), None)
        };
    let is_style_target = context_tag.eq_ignore_ascii_case("style");

    let children: Vec<NodeId> = d.children(target_dest).map(|n| n.id).collect();
    for c in children {
        let _ = d.detach_and_recycle_if_unreferenced(c);
    }

    if !html.is_empty() {
        let (fragment, container) =
            mango_html::parse_html_fragment(&html, &context_tag, context_ns.as_deref());
        adopt_children(&fragment, container, &mut d, target_dest);
    }
    if is_style_target {
        d.style_version = d.style_version.wrapping_add(1);
    }
    let style_changed = d.style_version != prev_sv;
    drop(d);

    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if style_changed && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
}

pub fn op_mango_get_outer_html(state: &mut OpState, node_id: u32) -> String {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return String::new(),
    };
    let d = doc.borrow();
    d.serialize_html(node_id_from_js(node_id))
}

pub fn op_mango_set_outer_html(state: &mut OpState, node_id: u32, html: String) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    let mut d = doc.borrow_mut();
    let prev_sv = d.style_version;
    let target = node_id_from_js(node_id);
    let Some(parent) = d.get(target).and_then(|n| n.parent) else {
        return;
    };
    let (context_tag, context_ns) =
        if let Some(NodeData::Element(el)) = d.get(parent).map(|n| &n.data) {
            (
                el.tag_name.to_string(),
                el.namespace.as_deref().map(str::to_string),
            )
        } else {
            ("body".to_string(), None)
        };
    let (fragment, container) =
        mango_html::parse_html_fragment(&html, &context_tag, context_ns.as_deref());
    adopt_children_before(&fragment, container, &mut d, parent, target);
    let _ = d.detach_and_recycle_if_unreferenced(target);
    let style_changed = d.style_version != prev_sv;
    drop(d);
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if style_changed && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
}

pub fn op_mango_get_template_content(state: &mut OpState, node_id: u32) -> u32 {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return 0,
    };
    let d = doc.borrow();
    d.template_contents(node_id_from_js(node_id))
        .map(node_id_to_js)
        .unwrap_or(0)
}

pub fn op_mango_set_adopted_stylesheets(
    state: &mut OpState,
    node_id: u32,
    sheets: Vec<String>,
) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    let mut d = doc.borrow_mut();
    d.style_version += 1;
    if node_id == 0 {
        d.adopted_stylesheets = sheets;
    } else {
        let nid = node_id_from_js(node_id);
        d.shadow_adopted_stylesheets.insert(nid, sheets);
    }
    if let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
}

pub fn op_mango_register_external_stylesheet(
    state: &mut OpState,
    node_id: u32,
    url: String,
    css: String,
) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    {
        let mut d = doc.borrow_mut();
        d.style_version += 1;
        if !url.is_empty() {
            d.imported_stylesheet_texts.insert(url, css.clone());
        }
        if node_id != 0 {
            d.dynamic_link_stylesheets
                .insert(node_id_from_js(node_id), css);
        }
    }
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>() {
        *cs.borrow_mut() = None;
    }
}
