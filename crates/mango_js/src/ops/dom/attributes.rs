use crate::op_compat::OpState;
use mango_html::dom::{NodeData, node_id_from_js};

use crate::dom_bindings::{DomDirtyFlag, SharedDocument};

// ── DOM Attributes Ops ───────────────────────────────────────────────────────

pub fn op_mango_get_attribute(
    state: &mut OpState,
    node_id: u32,
    name: String,
) -> Option<String> {
    let doc = state.try_borrow::<SharedDocument>()?;
    let d = doc.borrow();
    d.get(node_id_from_js(node_id)).and_then(|n| match &n.data {
        NodeData::Element(el) => el.get_attribute(&name).map(|s| s.to_string()),
        _ => None,
    })
}

pub fn op_mango_set_attribute(
    state: &mut OpState,
    node_id: u32,
    name: String,
    val: String,
) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    let mut d = doc.borrow_mut();
    let nid = node_id_from_js(node_id);
    d.set_attribute(nid, &name, &val);
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if (name.eq_ignore_ascii_case("href")
        || name.eq_ignore_ascii_case("rel")
        || name.eq_ignore_ascii_case("media")
        || name.eq_ignore_ascii_case("disabled"))
        && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>()
    {
        *cs.borrow_mut() = None;
    }
}

pub fn op_mango_remove_attribute(state: &mut OpState, node_id: u32, name: String) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    let mut d = doc.borrow_mut();
    let nid = node_id_from_js(node_id);
    d.remove_attribute(nid, &name);
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
    if (name.eq_ignore_ascii_case("href")
        || name.eq_ignore_ascii_case("rel")
        || name.eq_ignore_ascii_case("media")
        || name.eq_ignore_ascii_case("disabled"))
        && let Some(cs) = state.try_borrow::<crate::dom_bindings::CachedStylesheets>()
    {
        *cs.borrow_mut() = None;
    }
}

pub fn op_mango_has_attribute(state: &mut OpState, node_id: u32, name: String) -> bool {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return false,
    };
    let d = doc.borrow();
    d.get(node_id_from_js(node_id))
        .map(|n| match &n.data {
            NodeData::Element(el) => el.get_attribute(&name).is_some(),
            _ => false,
        })
        .unwrap_or(false)
}

pub fn op_mango_get_attribute_names(state: &mut OpState, node_id: u32) -> Vec<String> {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return Vec::new(),
    };
    let d = doc.borrow();
    d.get(node_id_from_js(node_id))
        .map(|n| match &n.data {
            NodeData::Element(el) => el.attributes.iter().map(|(k, _)| k.to_string()).collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default()
}

// ── DOM Dataset Ops ──────────────────────────────────────────────────────────

pub fn op_mango_get_dataset_value(
    state: &mut OpState,
    node_id: u32,
    key: String,
) -> Option<String> {
    let doc = state.try_borrow::<SharedDocument>()?;
    let d = doc.borrow();
    let mut attr_name = String::from("data-");
    for ch in key.chars() {
        if ch.is_ascii_uppercase() {
            attr_name.push('-');
            attr_name.push(ch.to_ascii_lowercase());
        } else {
            attr_name.push(ch);
        }
    }
    d.get(node_id_from_js(node_id)).and_then(|n| match &n.data {
        NodeData::Element(el) => el.get_attribute(&attr_name).map(|s| s.to_string()),
        _ => None,
    })
}

pub fn op_mango_set_dataset_value(
    state: &mut OpState,
    node_id: u32,
    key: String,
    val: String,
) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    let mut attr_name = String::from("data-");
    for ch in key.chars() {
        if ch.is_ascii_uppercase() {
            attr_name.push('-');
            attr_name.push(ch.to_ascii_lowercase());
        } else {
            attr_name.push(ch);
        }
    }
    let mut d = doc.borrow_mut();
    if let Some(node) = d.get_mut(node_id_from_js(node_id))
        && let NodeData::Element(ref mut elem) = node.data
    {
        if let Some(attr) = elem.attributes.iter_mut().find(|(k, _)| k == &attr_name) {
            attr.1 = val;
        } else {
            elem.attributes.push((attr_name.into(), val));
        }
        if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
            *dirty.borrow_mut() = true;
        }
    }
}

pub fn op_mango_remove_dataset_value(state: &mut OpState, node_id: u32, key: String) {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return,
    };
    let mut attr_name = String::from("data-");
    for ch in key.chars() {
        if ch.is_ascii_uppercase() {
            attr_name.push('-');
            attr_name.push(ch.to_ascii_lowercase());
        } else {
            attr_name.push(ch);
        }
    }
    let mut d = doc.borrow_mut();
    if let Some(node) = d.get_mut(node_id_from_js(node_id))
        && let NodeData::Element(ref mut elem) = node.data
    {
        elem.attributes.retain(|(k, _)| k != &attr_name);
        if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
            *dirty.borrow_mut() = true;
        }
    }
}

pub fn op_mango_get_dataset_keys(state: &mut OpState, node_id: u32) -> Vec<String> {
    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d,
        None => return Vec::new(),
    };
    let d = doc.borrow();
    match d.get(node_id_from_js(node_id)).map(|n| &n.data) {
        Some(NodeData::Element(el)) => el
            .attributes
            .iter()
            .filter_map(|(k, _)| {
                k.strip_prefix("data-").map(|rest| {
                    let mut camel = String::with_capacity(rest.len());
                    let mut chars = rest.chars().peekable();
                    while let Some(ch) = chars.next() {
                        if ch == '-' {
                            if let Some(&next) = chars.peek() {
                                if next.is_ascii_lowercase() {
                                    chars.next();
                                    camel.push(next.to_ascii_uppercase());
                                    continue;
                                }
                            }
                            camel.push('-');
                        } else {
                            camel.push(ch);
                        }
                    }
                    camel
                })
            })
            .collect(),
        _ => Vec::new(),
    }
}
