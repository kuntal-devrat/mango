//! Rule matching, container sizing, and cascade candidate collection.

use std::collections::{HashMap, HashSet};

use mango_html::dom::{Document, ElementData, NodeData, NodeId};

use crate::cascade::media::matches_container_query;
use crate::cascade::types::{IndexedContainerRule, IndexedRule, MatchedDeclaration};
use crate::specificity::Specificity;

pub(crate) use super::container::find_container_size_for_node;
use super::index::RuleIndex;
pub(crate) use super::scope::*;

type ContainerSizeCache<'a> = smallvec::SmallVec<[(Option<&'a str>, Option<(f32, f32)>); 4]>;

#[inline]
fn get_case_insensitive<'a, V>(map: &'a HashMap<String, V>, key: &str) -> Option<&'a V> {
    if key.bytes().any(|b| b.is_ascii_uppercase()) {
        map.get(&key.to_ascii_lowercase())
    } else {
        map.get(key)
    }
}

#[inline]
fn try_apply_cand<'a>(
    cand: &'a IndexedRule<'a>,
    seen_rules: &mut HashSet<usize>,
    node_id: NodeId,
    doc: &Document,
    filter: Option<&selectors::bloom::BloomFilter>,
    fast_mask: u64,
    out: &mut smallvec::SmallVec<[MatchedDeclaration<'a>; 32]>,
) {
    if cand.ancestor_bloom_mask != 0 && (cand.ancestor_bloom_mask & !fast_mask) != 0 {
        return;
    }
    if seen_rules.insert(cand.source_order) {
        apply_style_rule(cand, node_id, doc, filter, fast_mask, out);
    }
}

pub(crate) fn apply_style_rule<'a>(
    cand: &'a IndexedRule<'a>,
    node_id: NodeId,
    doc: &Document,
    bloom_filter: Option<&selectors::bloom::BloomFilter>,
    fast_mask: u64,
    out: &mut smallvec::SmallVec<[MatchedDeclaration<'a>; 32]>,
) {
    // 64-bit ancestor bloom filter rejection in a single CPU instruction (Chromium LayoutNG parity):
    if cand.ancestor_bloom_mask != 0 && (cand.ancestor_bloom_mask & !fast_mask) != 0 {
        return;
    }

    let style_rule = cand.style_rule;
    let expanded_declarations = &cand.expanded_declarations;
    let origin = cand.origin;
    let layer_path = &cand.layer_path;
    let scope_chain = &cand.scope_chain;
    let rule_source_order = cand.source_order;
    let winning_root = if !scope_chain.is_empty() {
        if let Some(root_node) = match_scope_chain(scope_chain, node_id, doc, style_rule, None) {
            Some(root_node)
        } else {
            return;
        }
    } else {
        None
    };

    let scope_proximity = winning_root.map(|root| {
        let mut hops = 0u32;
        let mut cur = node_id;
        while cur.raw() != root.raw() {
            if let Some(parent) = doc
                .get(cur)
                .and_then(|n| n.parent)
                .or_else(|| doc.get_host_for_shadow_root(cur))
            {
                hops += 1;
                cur = parent;
            } else {
                break;
            }
        }
        hops
    });

    if let Some(root_node) = winning_root {
        crate::selectors::set_current_scope_root(Some(root_node));
    }

    let mut max_specificity: Option<Specificity> = None;
    let mut non_visited_match = false;
    for complex_sel in &style_rule.selectors.selectors {
        // Enforce shadow boundary:
        // If matching against a shadow host with shadow stylesheets, only :host selectors match.
        if let Some(host_id) = crate::selectors::current_host_element() {
            if host_id.raw() == node_id.raw()
                && !selector_targets_host(complex_sel)
                && winning_root.map(|r| r.raw()) != Some(host_id.raw())
            {
                continue;
            }
        }
        if winning_root.map(|r| r.raw()) == Some(node_id.raw()) {
            if !selector_targets_host(complex_sel) {
                continue;
            }
        }
        let m = complex_sel.matches_with_filter(node_id, doc, bloom_filter);
        if m {
            if !is_visited_selector(complex_sel) {
                non_visited_match = true;
            }
            let spec = Specificity::of(complex_sel);
            max_specificity = Some(match max_specificity {
                Some(current) => current.max(spec),
                None => spec,
            });
        }
    }

    if winning_root.is_some() {
        crate::selectors::set_current_scope_root(None);
    }

    if let Some(specificity) = max_specificity {
        let is_visited_only = !non_visited_match;
        let mut decl_idx = 0;
        for decl in expanded_declarations.iter() {
            if is_visited_only && !is_allowed_visited_property(&decl.name) {
                continue;
            }
            decl_idx += 1;
            out.push(MatchedDeclaration {
                declaration: std::borrow::Cow::Borrowed(decl),
                specificity,
                origin,
                source_order: rule_source_order * 1000 + decl_idx,
                layer_path: std::borrow::Cow::Borrowed(layer_path),
                rule_id: rule_source_order,
                scope_proximity,
            });
        }
    }
}

pub(crate) fn apply_container_rule<'a>(
    cand: &'a IndexedContainerRule<'a>,
    node_id: NodeId,
    doc: &Document,
    bloom_filter: Option<&selectors::bloom::BloomFilter>,
    fast_mask: u64,
    out: &mut smallvec::SmallVec<[MatchedDeclaration<'a>; 32]>,
) {
    if cand.ancestor_bloom_mask != 0 && (cand.ancestor_bloom_mask & !fast_mask) != 0 {
        return;
    }

    let style_rule = cand.style_rule;
    let expanded_declarations = &cand.expanded_declarations;
    let origin = cand.origin;
    let layer_path = &cand.layer_path;
    let scope_chain = &cand.scope_chain;
    let rule_source_order = cand.source_order;

    let winning_root = if !scope_chain.is_empty() {
        if let Some(root_node) = match_scope_chain(scope_chain, node_id, doc, style_rule, None) {
            Some(root_node)
        } else {
            return;
        }
    } else {
        None
    };

    let scope_proximity = winning_root.map(|root| {
        let mut hops = 0u32;
        let mut cur = node_id;
        while cur.raw() != root.raw() {
            if let Some(parent) = doc
                .get(cur)
                .and_then(|n| n.parent)
                .or_else(|| doc.get_host_for_shadow_root(cur))
            {
                hops += 1;
                cur = parent;
            } else {
                break;
            }
        }
        hops
    });

    if let Some(root_node) = winning_root {
        crate::selectors::set_current_scope_root(Some(root_node));
    }

    let mut max_specificity: Option<Specificity> = None;
    let mut non_visited_match = false;
    for complex_sel in &style_rule.selectors.selectors {
        if let Some(host_id) = crate::selectors::current_host_element() {
            if host_id.raw() == node_id.raw()
                && !selector_targets_host(complex_sel)
                && winning_root.map(|r| r.raw()) != Some(host_id.raw())
            {
                continue;
            }
        }
        if winning_root.map(|r| r.raw()) == Some(node_id.raw()) {
            if !selector_targets_host(complex_sel) {
                continue;
            }
        }
        let m = complex_sel.matches_with_filter(node_id, doc, bloom_filter);
        if m {
            if !is_visited_selector(complex_sel) {
                non_visited_match = true;
            }
            let spec = Specificity::of(complex_sel);
            max_specificity = Some(match max_specificity {
                Some(current) => current.max(spec),
                None => spec,
            });
        }
    }

    if winning_root.is_some() {
        crate::selectors::set_current_scope_root(None);
    }

    if let Some(specificity) = max_specificity {
        let is_visited_only = !non_visited_match;
        let mut decl_idx = 0;
        for decl in expanded_declarations.iter() {
            if is_visited_only && !is_allowed_visited_property(&decl.name) {
                continue;
            }
            decl_idx += 1;
            out.push(MatchedDeclaration {
                declaration: std::borrow::Cow::Borrowed(decl),
                specificity,
                origin,
                source_order: rule_source_order * 1000 + decl_idx,
                layer_path: std::borrow::Cow::Borrowed(layer_path),
                rule_id: rule_source_order,
                scope_proximity,
            });
        }
    }
}

fn is_visited_selector(complex_sel: &crate::selectors::ComplexSelector) -> bool {
    let subject = if let Some((_, compound)) = complex_sel.tail.last() {
        compound
    } else {
        &complex_sel.head
    };
    subject.simple_selectors.iter().any(|s| match s {
        crate::selectors::SimpleSelector::PseudoClass(p) => p.eq_ignore_ascii_case("visited"),
        _ => false,
    })
}

fn is_allowed_visited_property(prop: &str) -> bool {
    matches!(
        prop,
        "color"
            | "background-color"
            | "border-top-color"
            | "border-right-color"
            | "border-bottom-color"
            | "border-left-color"
            | "outline-color"
            | "column-rule-color"
            | "fill"
            | "stroke"
    )
}

thread_local! {
    static SEEN_RULES_POOL: std::cell::RefCell<HashSet<usize>> =
        std::cell::RefCell::new(HashSet::with_capacity(128));
}

fn with_seen_rules<R>(f: impl FnOnce(&mut HashSet<usize>) -> R) -> R {
    SEEN_RULES_POOL.with(|cell| {
        if let Ok(mut set) = cell.try_borrow_mut() {
            set.clear();
            f(&mut set)
        } else {
            let mut fallback = HashSet::with_capacity(32);
            f(&mut fallback)
        }
    })
}

pub(crate) fn collect_matches_for_node<'a>(
    index: &'a RuleIndex<'a>,
    node_id: NodeId,
    doc: &Document,
    elem: &ElementData,
    source_order: &mut usize,
    out: &mut smallvec::SmallVec<[MatchedDeclaration<'a>; 32]>,
) {
    collect_matches_for_node_with_filter(index, node_id, doc, elem, source_order, None, None, out);
}

pub(crate) fn collect_matches_for_node_with_filter<'a>(
    index: &'a RuleIndex<'a>,
    node_id: NodeId,
    doc: &Document,
    elem: &ElementData,
    _source_order: &mut usize,
    explicit_filter: Option<&selectors::bloom::BloomFilter>,
    explicit_fast_mask: Option<u64>,
    out: &mut smallvec::SmallVec<[MatchedDeclaration<'a>; 32]>,
) {
    with_seen_rules(|seen_rules| {
        let local_af;
        let (filter, fast_mask) = if let Some(f) = explicit_filter {
            (Some(f), explicit_fast_mask.unwrap_or(!0u64))
        } else {
            local_af = crate::cascade::AncestorFilter::from_ancestors(doc, node_id);
            (Some(local_af.filter()), local_af.fast_mask())
        };

        // 0. Root rules (only for <html>)
        if elem.tag_name.eq_ignore_ascii_case("html") {
            for cand in &index.root_rules {
                try_apply_cand(cand, seen_rules, node_id, doc, filter, fast_mask, out);
            }
        }

        // 1. Universal rules (always candidates)
        for cand in &index.universal_rules {
            try_apply_cand(cand, seen_rules, node_id, doc, filter, fast_mask, out);
        }

        // 2. Tag name bucket
        if let Some(rules) = get_case_insensitive(&index.tag_rules, &elem.tag_name) {
            for cand in rules {
                try_apply_cand(cand, seen_rules, node_id, doc, filter, fast_mask, out);
            }
        }

        // 3. ID bucket
        if let Some(id) = elem.id()
            && let Some(rules) = index.id_rules.get(id)
        {
            for cand in rules {
                try_apply_cand(cand, seen_rules, node_id, doc, filter, fast_mask, out);
            }
        }

        // 4. Class buckets
        for cls in elem.classes() {
            if let Some(rules) = index.class_rules.get(cls) {
                for cand in rules {
                    try_apply_cand(cand, seen_rules, node_id, doc, filter, fast_mask, out);
                }
            }
        }

        // 4.5 Attribute buckets
        for (attr_name, _) in &elem.attributes {
            if let Some(rules) = get_case_insensitive(&index.attr_rules, attr_name) {
                for cand in rules {
                    try_apply_cand(cand, seen_rules, node_id, doc, filter, fast_mask, out);
                }
            }
        }

        // 5. Container rules
        if !index.container_rules.is_empty() {
            let mut cached_container_sizes: ContainerSizeCache<'_> = smallvec::SmallVec::new();
            for cand in &index.container_rules {
                if (cand.ancestor_bloom_mask == 0 || (cand.ancestor_bloom_mask & !fast_mask) == 0)
                    && seen_rules.insert(cand.source_order)
                {
                    let cand_name = cand.name.as_deref();
                    let size = if let Some((_, sz)) = cached_container_sizes
                        .iter()
                        .find(|(name, _)| *name == cand_name)
                    {
                        *sz
                    } else {
                        let sz = index.find_container_size_for_node(node_id, doc, cand_name);
                        cached_container_sizes.push((cand_name, sz));
                        sz
                    };
                    if let Some((cw, ch)) = size
                        && matches_container_query(&cand.query, cw, ch)
                    {
                        apply_container_rule(cand, node_id, doc, filter, fast_mask, out);
                    }
                }
            }
        }
    });
}

pub(crate) fn collect_part_matches_for_node<'a>(
    index: &'a RuleIndex<'a>,
    node_id: NodeId,
    doc: &Document,
    _source_order: &mut usize,
    out: &mut smallvec::SmallVec<[MatchedDeclaration<'a>; 32]>,
) {
    with_seen_rules(|seen_rules| {
        for cand in &index.universal_rules {
            let is_part_rule = cand.style_rule.selectors.selectors.iter().any(|s| {
                let subject = if let Some((_, compound)) = s.tail.last() {
                    compound
                } else {
                    &s.head
                };
                subject.has_part_pseudo()
            });
            if !is_part_rule {
                continue;
            }
            if !seen_rules.insert(cand.source_order) {
                continue;
            }
            apply_style_rule(cand, node_id, doc, None, !0u64, out);
        }
    });
}

pub(crate) fn collect_pseudo_matches_for_node<'a>(
    index: &'a RuleIndex<'a>,
    node_id: NodeId,
    doc: &Document,
    pseudo: &str,
    _source_order: &mut usize,
    out: &mut smallvec::SmallVec<[MatchedDeclaration<'a>; 32]>,
) {
    let pseudo_lower;
    let pseudo_name: &str = if pseudo.bytes().any(|b| b.is_ascii_uppercase()) {
        pseudo_lower = pseudo.to_ascii_lowercase();
        &pseudo_lower
    } else {
        pseudo
    };
    let Some(bucket) = index.pseudo_rules.get(pseudo_name) else {
        return;
    };

    let Some(node) = doc.get(node_id) else {
        return;
    };
    let NodeData::Element(elem) = &node.data else {
        return;
    };

    with_seen_rules(|seen_rules| {
        let mut check_cand =
            |cand: &'a IndexedRule<'a>,
             out: &mut smallvec::SmallVec<[MatchedDeclaration<'a>; 32]>| {
                if !seen_rules.insert(cand.source_order) {
                    return;
                }
                if let Some(host_id) = crate::selectors::current_host_element() {
                    if host_id.raw() == node_id.raw()
                        && !cand
                            .style_rule
                            .selectors
                            .selectors
                            .iter()
                            .any(selector_targets_host)
                    {
                        return;
                    }
                }
                let winning_root = if !cand.scope_chain.is_empty() {
                    if let Some(root_node) = match_scope_chain(
                        &cand.scope_chain,
                        node_id,
                        doc,
                        cand.style_rule,
                        Some(pseudo_name),
                    ) {
                        Some(root_node)
                    } else {
                        return;
                    }
                } else {
                    None
                };
                if let Some(root) = winning_root {
                    crate::selectors::set_current_scope_root(Some(root));
                }
                let mut max_specificity: Option<Specificity> = None;
                for complex_sel in &cand.style_rule.selectors.selectors {
                    if complex_sel.matches_pseudo_element(node_id, doc, pseudo) {
                        let spec = Specificity::of(complex_sel);
                        max_specificity = Some(match max_specificity {
                            Some(current) => current.max(spec),
                            None => spec,
                        });
                    }
                }
                if winning_root.is_some() {
                    crate::selectors::set_current_scope_root(None);
                }
                if let Some(specificity) = max_specificity {
                    let scope_proximity = winning_root.map(|root| {
                        let mut depth = 0u32;
                        let mut cur = Some(node_id);
                        while let Some(elem) = cur {
                            if elem.raw() == root.raw() {
                                break;
                            }
                            depth += 1;
                            cur = doc.get(elem).and_then(|n| n.parent);
                        }
                        depth
                    });
                    let mut decl_idx = 0;
                    for decl in cand.expanded_declarations.iter() {
                        decl_idx += 1;
                        out.push(MatchedDeclaration {
                            declaration: std::borrow::Cow::Borrowed(decl),
                            specificity,
                            origin: cand.origin,
                            source_order: cand.source_order * 1000 + decl_idx,
                            layer_path: std::borrow::Cow::Borrowed(&cand.layer_path[..]),
                            rule_id: cand.source_order,
                            scope_proximity,
                        });
                    }
                }
            };

        // 0. Root pseudo rules (only for <html>)
        if elem.tag_name.eq_ignore_ascii_case("html") {
            for cand in &bucket.root_rules {
                check_cand(cand, out);
            }
        }

        // 1. Universal pseudo rules
        for cand in &bucket.universal_rules {
            check_cand(cand, out);
        }

        // 2. Tag bucket
        if let Some(rules) = get_case_insensitive(&bucket.tag_rules, &elem.tag_name) {
            for cand in rules {
                check_cand(cand, out);
            }
        }

        // 3. ID bucket
        if let Some(id) = elem.id()
            && let Some(rules) = bucket.id_rules.get(id)
        {
            for cand in rules {
                check_cand(cand, out);
            }
        }

        // 4. Class buckets
        for cls in elem.classes() {
            if let Some(rules) = bucket.class_rules.get(cls) {
                for cand in rules {
                    check_cand(cand, out);
                }
            }
        }

        // 5. Attribute buckets
        for (attr_name, _) in &elem.attributes {
            if let Some(rules) = get_case_insensitive(&bucket.attr_rules, attr_name) {
                for cand in rules {
                    check_cand(cand, out);
                }
            }
        }

        // Container rules targeting pseudo-elements
        if !index.container_rules.is_empty() {
            let mut cached_container_sizes: ContainerSizeCache<'_> = smallvec::SmallVec::new();
            for cand in &index.container_rules {
                if !seen_rules.insert(cand.source_order) {
                    continue;
                }
                let has_pseudo = cand
                    .style_rule
                    .selectors
                    .selectors
                    .iter()
                    .any(|s| s.matches_pseudo_element(node_id, doc, pseudo));
                if !has_pseudo {
                    continue;
                }
                let cand_name = cand.name.as_deref();
                let size = if let Some((_, sz)) = cached_container_sizes
                    .iter()
                    .find(|(name, _)| *name == cand_name)
                {
                    *sz
                } else {
                    let sz = index.find_container_size_for_node(node_id, doc, cand_name);
                    cached_container_sizes.push((cand_name, sz));
                    sz
                };
                if let Some((cw, ch)) = size
                    && matches_container_query(&cand.query, cw, ch)
                {
                    let mut max_specificity: Option<Specificity> = None;
                    for complex_sel in &cand.style_rule.selectors.selectors {
                        if complex_sel.matches_pseudo_element(node_id, doc, pseudo) {
                            let spec = Specificity::of(complex_sel);
                            max_specificity = Some(match max_specificity {
                                Some(current) => current.max(spec),
                                None => spec,
                            });
                        }
                    }
                    if let Some(specificity) = max_specificity {
                        let mut decl_idx = 0;
                        for decl in cand.expanded_declarations.iter() {
                            decl_idx += 1;
                            out.push(MatchedDeclaration {
                                declaration: std::borrow::Cow::Borrowed(decl),
                                specificity,
                                origin: cand.origin,
                                source_order: cand.source_order * 1000 + decl_idx,
                                layer_path: std::borrow::Cow::Borrowed(&cand.layer_path[..]),
                                rule_id: cand.source_order,
                                scope_proximity: None,
                            });
                        }
                    }
                }
            }
        }
    });
}
