//! Stylesheet rule ingestion and bucketing for RuleIndex.

use std::sync::Arc;

use crate::cascade::media::matches_media_query_env;
use crate::cascade::types::{IndexedContainerRule, IndexedRule, KeySelector, Origin, ScopeDef};
use crate::parser::{Rule, StyleRule, Stylesheet};

use super::index::RuleIndex;
use super::keys::extract_subject_keys_from_is_where;

/// Longest `+` chain the style sharing key tracks; deeper chains disable style sharing.
const MAX_SIBLING_WINDOW: usize = 8;

/// Whether a pseudo-class matches on the element's absolute position among its siblings.
fn is_positional_pseudo(lower: &str) -> bool {
    lower.contains("first-")
        || lower.contains("last-")
        || lower.contains("nth-")
        || lower.contains("only-")
}

impl<'a> RuleIndex<'a> {
    /// Ingests all style rules, media queries, layers, and @property definitions from a parsed stylesheet.
    pub fn add_stylesheet(&mut self, sheet: &'a Stylesheet, origin: Origin, order: &mut usize) {
        let scoping_element = sheet.scoping_element;
        let implicit_scope = scoping_element.or(sheet.owner_parent);
        let initial_scope: Arc<[ScopeDef<'a>]> = if let Some(scop_id) = scoping_element {
            Arc::from([ScopeDef {
                root: None,
                limit: None,
                scoping_element: Some(scop_id),
            }])
        } else {
            Arc::from([])
        };
        self.add_rule_slice(
            &sheet.rules,
            Arc::from([]),
            &[],
            origin,
            order,
            initial_scope,
            implicit_scope,
        );
    }

    pub(crate) fn add_rule_slice(
        &mut self,
        rules: &'a [Rule],
        layer_path: Arc<[u32]>,
        parent_names: &[String],
        origin: Origin,
        order: &mut usize,
        scope_chain: Arc<[ScopeDef<'a>]>,
        implicit_scope: Option<mango_html::dom::NodeId>,
    ) {
        for rule in rules {
            match rule {
                Rule::Style(style_rule) => {
                    self.add_style_rule_with_layer_and_scope(
                        style_rule,
                        origin,
                        order,
                        layer_path.clone(),
                        scope_chain.clone(),
                    );
                }
                Rule::Media(media_rule) => {
                    if matches_media_query_env(
                        &media_rule.query,
                        self.viewport_width,
                        self.viewport_height,
                        &self.env,
                    ) {
                        self.add_rule_slice(
                            &media_rule.rules,
                            layer_path.clone(),
                            parent_names,
                            origin,
                            order,
                            scope_chain.clone(),
                            implicit_scope,
                        );
                    }
                }
                Rule::Container(container_rule) => {
                    for style_rule in &container_rule.rules {
                        *order += 1;
                        let expanded_declarations = crate::cascade::types::expand_rule_declarations(
                            &style_rule.declarations,
                        );
                        let mask = style_rule
                            .selectors
                            .selectors
                            .first()
                            .map(compute_ancestor_bloom_mask)
                            .unwrap_or(0);
                        self.container_rules.push(IndexedContainerRule {
                            name: container_rule.name.clone(),
                            query: container_rule.query.clone(),
                            style_rule,
                            origin,
                            source_order: *order,
                            expanded_declarations,
                            layer_path: layer_path.clone(),
                            scope_chain: scope_chain.clone(),
                            ancestor_bloom_mask: mask,
                        });
                    }
                }
                Rule::Import(import) => {
                    if let Some(ref lname) = import.layer {
                        let _ = self.resolve_layer_path(
                            if lname.is_empty() {
                                None
                            } else {
                                Some(lname.as_str())
                            },
                            parent_names,
                        );
                    }
                }
                Rule::Property(prop_rule) => {
                    *order += 1;
                    self.add_property_rule(prop_rule, layer_path.clone(), *order);
                }
                Rule::Layer(layer_rule) => {
                    let (nested_path, nested_names) =
                        self.resolve_layer_path(layer_rule.name.as_deref(), parent_names);
                    self.add_rule_slice(
                        &layer_rule.rules,
                        nested_path,
                        &nested_names,
                        origin,
                        order,
                        scope_chain.clone(),
                        implicit_scope,
                    );
                }
                Rule::Scope(scope_rule) => {
                    let parent_scopes: Vec<ScopeDef<'a>> = scope_chain.iter().cloned().collect();
                    let parent_scoping = parent_scopes
                        .last()
                        .and_then(|s| s.scoping_element)
                        .or(implicit_scope);
                    self.add_scope_rules(
                        scope_rule,
                        origin,
                        order,
                        layer_path.clone(),
                        &parent_scopes,
                        parent_scoping,
                    );
                }
                Rule::Keyframes(kf) => {
                    *order += 1;
                    self.add_keyframes_rule(kf, layer_path.clone(), *order);
                }
                Rule::PositionTry(pos_try) => {
                    self.position_try_rules
                        .insert(pos_try.name.clone(), pos_try.declarations.clone());
                }
                Rule::ViewTransition(vt) => {
                    self.view_transition = Some(vt.clone());
                }
                _ => {}
            }
        }
    }

    pub(crate) fn resolve_layer_path(
        &mut self,
        declared_name: Option<&str>,
        parent_names: &[String],
    ) -> (Arc<[u32]>, Vec<String>) {
        let (name_owned, is_anon) = match declared_name {
            Some(n) => (n.to_string(), false),
            None => {
                self.anon_layer_counter += 1;
                (format!("__anon_{}", self.anon_layer_counter), true)
            }
        };

        let mut parts = parent_names.to_vec();
        if !is_anon {
            for subpart in name_owned.split('.') {
                let trimmed = subpart.trim();
                if !trimmed.is_empty() {
                    parts.push(trimmed.to_string());
                }
            }
        } else {
            parts.push(name_owned);
        }

        let str_refs: Vec<&str> = parts.iter().map(|s| s.as_str()).collect();
        let path = self.layer_scope.resolve_path(&str_refs);
        (Arc::from(path.as_slice()), parts)
    }

    pub(crate) fn add_scope_rules(
        &mut self,
        scope_rule: &'a crate::parser::ScopeRule,
        origin: Origin,
        order: &mut usize,
        layer_path: Arc<[u32]>,
        parent_scopes: &[ScopeDef<'a>],
        scoping_element: Option<mango_html::dom::NodeId>,
    ) {
        let mut current_scopes = parent_scopes.to_vec();
        current_scopes.push(ScopeDef {
            root: scope_rule.root.as_ref(),
            limit: scope_rule.limit.as_ref(),
            scoping_element,
        });
        let scope_chain: Arc<[ScopeDef<'a>]> = Arc::from(current_scopes.as_slice());
        self.add_rule_slice(
            &scope_rule.rules,
            layer_path,
            &[],
            origin,
            order,
            scope_chain,
            scoping_element,
        );
    }

    pub(crate) fn add_style_rule_with_layer_and_scope(
        &mut self,
        style_rule: &'a StyleRule,
        origin: Origin,
        order: &mut usize,
        layer_path: Arc<[u32]>,
        scope_chain: Arc<[ScopeDef<'a>]>,
    ) {
        *order += 1;
        let rule_order = *order;
        let expanded_declarations =
            crate::cascade::types::expand_rule_declarations(&style_rule.declarations);

        for complex_sel in &style_rule.selectors.selectors {
            let mut next_sibling_depth = 0usize;
            let mut uses_next_sibling = false;
            for (comb, _) in &complex_sel.tail {
                match comb {
                    crate::selectors::Combinator::NextSibling => {
                        uses_next_sibling = true;
                        next_sibling_depth += 1;
                    }
                    crate::selectors::Combinator::SubsequentSibling => {
                        self.has_subsequent_sibling_rules = true;
                    }
                    _ => {}
                }
            }
            if uses_next_sibling {
                self.sibling_window = self.sibling_window.max(next_sibling_depth);
                // Deeper chains than the sharing key encodes fall back to no sharing.
                if next_sibling_depth > MAX_SIBLING_WINDOW {
                    self.has_sibling_positional_rules = true;
                }
            }
            for s in complex_sel.head.simple_selectors.iter().chain(
                complex_sel
                    .tail
                    .iter()
                    .flat_map(|(_, c)| c.simple_selectors.iter()),
            ) {
                if let crate::selectors::SimpleSelector::PseudoClass(p) = s {
                    let plower = p.to_ascii_lowercase();
                    if plower.starts_with("first-") {
                        self.has_first_rules = true;
                    } else if plower.starts_with("last-") {
                        self.has_last_rules = true;
                    } else if plower.starts_with("nth-") {
                        self.has_nth_rules = true;
                    } else if plower == "empty" {
                        self.has_empty_rules = true;
                    } else if plower.starts_with("has(") {
                        self.has_has_rules = true;
                    }
                    if uses_next_sibling && is_positional_pseudo(&plower) {
                        self.has_sibling_positional_rules = true;
                    }
                }
            }

            let subject = if let Some((_, compound)) = complex_sel.tail.last() {
                compound
            } else {
                &complex_sel.head
            };

            let ancestor_bloom_mask = compute_ancestor_bloom_mask(complex_sel);
            let indexed = IndexedRule {
                style_rule,
                origin,
                source_order: rule_order,
                layer_path: layer_path.clone(),
                scope_chain: scope_chain.clone(),
                expanded_declarations: expanded_declarations.clone(),
                ancestor_bloom_mask,
            };

            // 1. Check if subject targets a pseudo-element
            let mut pseudo_target = None;
            for s in &subject.simple_selectors {
                if let crate::selectors::SimpleSelector::PseudoElement(p) = s {
                    let plower = p.to_ascii_lowercase();
                    if !plower.starts_with("slotted") && !plower.starts_with("part") {
                        pseudo_target = Some(plower);
                        break;
                    }
                }
            }

            if let Some(mut pseudo) = pseudo_target {
                if pseudo == "-webkit-input-placeholder"
                    || pseudo == "-moz-placeholder"
                    || pseudo == "-ms-input-placeholder"
                {
                    pseudo = "placeholder".to_string();
                } else if pseudo == "-moz-selection" {
                    pseudo = "selection".to_string();
                }
                let bucket = self.pseudo_rules.entry(pseudo).or_default();
                let mut key_id: Option<&str> = None;
                let mut key_class: Option<&str> = None;
                let mut key_tag: Option<&str> = None;
                let mut key_attr: Option<&str> = None;
                let mut is_root = false;
                let mut is_where_keys = None;

                for s in &subject.simple_selectors {
                    match s {
                        crate::selectors::SimpleSelector::Id(id) if key_id.is_none() => {
                            key_id = Some(id.as_str());
                        }
                        crate::selectors::SimpleSelector::Class(cls) if key_class.is_none() => {
                            key_class = Some(cls.as_str());
                        }
                        crate::selectors::SimpleSelector::Type(tag) if key_tag.is_none() => {
                            key_tag = Some(tag.as_str());
                        }
                        crate::selectors::SimpleSelector::Attribute { name, .. }
                            if key_attr.is_none() =>
                        {
                            key_attr = Some(name.as_str());
                        }
                        crate::selectors::SimpleSelector::PseudoClass(p) => {
                            if p.eq_ignore_ascii_case("root") {
                                is_root = true;
                            } else if (p.starts_with("is(") || p.starts_with("where("))
                                && is_where_keys.is_none()
                            {
                                is_where_keys = extract_subject_keys_from_is_where(p);
                            }
                        }
                        _ => {}
                    }
                }

                if let Some(id) = key_id {
                    bucket
                        .id_rules
                        .entry(id.to_string())
                        .or_default()
                        .push(indexed);
                } else if let Some(cls) = key_class {
                    bucket
                        .class_rules
                        .entry(cls.to_string())
                        .or_default()
                        .push(indexed);
                } else if let Some(tag) = key_tag {
                    bucket
                        .tag_rules
                        .entry(tag.to_ascii_lowercase())
                        .or_default()
                        .push(indexed);
                } else if let Some(attr) = key_attr {
                    bucket
                        .attr_rules
                        .entry(attr.to_ascii_lowercase())
                        .or_default()
                        .push(indexed);
                } else if is_root {
                    bucket.root_rules.push(indexed);
                } else if let Some(keys) = is_where_keys {
                    for k in keys {
                        match k {
                            KeySelector::Id(id) => {
                                bucket.id_rules.entry(id).or_default().push(indexed.clone());
                            }
                            KeySelector::Class(cls) => {
                                bucket
                                    .class_rules
                                    .entry(cls)
                                    .or_default()
                                    .push(indexed.clone());
                            }
                            KeySelector::Tag(tag) => {
                                bucket
                                    .tag_rules
                                    .entry(tag)
                                    .or_default()
                                    .push(indexed.clone());
                            }
                            KeySelector::Attr(attr) => {
                                bucket
                                    .attr_rules
                                    .entry(attr)
                                    .or_default()
                                    .push(indexed.clone());
                            }
                            KeySelector::Root => bucket.root_rules.push(indexed.clone()),
                        }
                    }
                } else {
                    bucket.universal_rules.push(indexed);
                }
                continue;
            }

            let has_part = subject.simple_selectors.iter().any(|s| match s {
                crate::selectors::SimpleSelector::PseudoElement(p) => {
                    p.to_ascii_lowercase().starts_with("part(")
                }
                _ => false,
            });

            if has_part {
                self.universal_rules.push(indexed);
                continue;
            }

            // 2. Classify key selector: ID > Class > Tag > Attr > Root > :is/:where > Universal
            let mut key_id: Option<&str> = None;
            let mut key_class: Option<&str> = None;
            let mut key_tag: Option<&str> = None;
            let mut key_attr: Option<&str> = None;
            let mut is_root = false;
            let mut is_where_keys = None;

            for s in &subject.simple_selectors {
                match s {
                    crate::selectors::SimpleSelector::Id(id) if key_id.is_none() => {
                        key_id = Some(id.as_str());
                    }
                    crate::selectors::SimpleSelector::Class(cls) if key_class.is_none() => {
                        key_class = Some(cls.as_str());
                    }
                    crate::selectors::SimpleSelector::Type(tag) if key_tag.is_none() => {
                        key_tag = Some(tag.as_str());
                    }
                    crate::selectors::SimpleSelector::Attribute { name, .. }
                        if key_attr.is_none() =>
                    {
                        key_attr = Some(name.as_str());
                    }
                    crate::selectors::SimpleSelector::PseudoClass(p) => {
                        if p.eq_ignore_ascii_case("root") {
                            is_root = true;
                        } else if (p.starts_with("is(") || p.starts_with("where("))
                            && is_where_keys.is_none()
                        {
                            is_where_keys = extract_subject_keys_from_is_where(p);
                        }
                    }
                    _ => {}
                }
            }

            if let Some(id) = key_id {
                self.id_rules
                    .entry(id.to_string())
                    .or_default()
                    .push(indexed);
            } else if let Some(cls) = key_class {
                self.class_rules
                    .entry(cls.to_string())
                    .or_default()
                    .push(indexed);
            } else if let Some(tag) = key_tag {
                self.tag_rules
                    .entry(tag.to_ascii_lowercase())
                    .or_default()
                    .push(indexed);
            } else if let Some(attr) = key_attr {
                self.attr_rules
                    .entry(attr.to_ascii_lowercase())
                    .or_default()
                    .push(indexed);
            } else if is_root {
                self.root_rules.push(indexed);
            } else if let Some(keys) = is_where_keys {
                for k in keys {
                    match k {
                        KeySelector::Id(id) => {
                            self.id_rules.entry(id).or_default().push(indexed.clone());
                        }
                        KeySelector::Class(cls) => {
                            self.class_rules
                                .entry(cls)
                                .or_default()
                                .push(indexed.clone());
                        }
                        KeySelector::Tag(tag) => {
                            self.tag_rules.entry(tag).or_default().push(indexed.clone());
                        }
                        KeySelector::Attr(attr) => {
                            self.attr_rules
                                .entry(attr)
                                .or_default()
                                .push(indexed.clone());
                        }
                        KeySelector::Root => self.root_rules.push(indexed.clone()),
                    }
                }
            } else {
                self.universal_rules.push(indexed);
            }
        }

        // Track rules that define container properties for fast O(1) container lookups
        let declares_container = style_rule.declarations.iter().any(|d| {
            let n = d.name.to_ascii_lowercase();
            n == "container-type" || n == "container" || n == "contain" || n == "container-name"
        });
        if declares_container {
            self.container_def_rules.push(IndexedRule {
                style_rule,
                origin,
                source_order: rule_order,
                layer_path: layer_path.clone(),
                scope_chain: scope_chain.clone(),
                expanded_declarations,
                ancestor_bloom_mask: 0,
            });
        }
    }
}

/// Precomputes a 64-bit ancestor bloom bitmask for complex selectors with ancestor combinators.
fn compute_ancestor_bloom_mask(complex_sel: &crate::selectors::ComplexSelector) -> u64 {
    if complex_sel.tail.is_empty() {
        return 0;
    }
    let mut mask = 0u64;
    let mut check_compounds: smallvec::SmallVec<[&crate::selectors::CompoundSelector; 4]> =
        smallvec::SmallVec::new();

    // Walk right-to-left from the subject:
    // Only compounds connected via ancestor combinators (Child/Descendant)
    // without intervening sibling combinators are guaranteed ancestors of the subject.
    let mut i = complex_sel.tail.len();
    while i > 0 {
        let (comb, _) = &complex_sel.tail[i - 1];
        if !matches!(
            comb,
            crate::selectors::Combinator::Descendant | crate::selectors::Combinator::Child
        ) {
            break;
        }
        if i >= 2 {
            check_compounds.push(&complex_sel.tail[i - 2].1);
        } else {
            check_compounds.push(&complex_sel.head);
        }
        i -= 1;
    }
    for compound in check_compounds {
        for simple in &compound.simple_selectors {
            match simple {
                crate::selectors::SimpleSelector::Type(tag) => {
                    let tag_lower = tag.to_ascii_lowercase();
                    mask |= crate::cascade::types::bloom_mask_u64(
                        mango_core::Atom::from(tag_lower.as_str()).precomputed_hash(),
                    );
                }
                crate::selectors::SimpleSelector::Class(cls) => {
                    mask |= crate::cascade::types::bloom_mask_u64(
                        mango_core::Atom::from(cls.as_str()).precomputed_hash(),
                    );
                }
                crate::selectors::SimpleSelector::Id(id) => {
                    mask |= crate::cascade::types::bloom_mask_u64(
                        mango_core::Atom::from(id.as_str()).precomputed_hash(),
                    );
                }
                _ => {}
            }
        }
    }
    mask
}
