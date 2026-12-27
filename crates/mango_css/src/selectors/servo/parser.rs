use cssparser::ToCss;
use mango_html::dom::{Document, NodeData, NodeId};
use selectors::bloom::BloomFilter;
use selectors::matching::MatchingContext;

use super::{MangoElement, MangoSelectorImpl, NonTSPseudoClass, PseudoElement};

/// Selector parser using Servo's parser engine.
pub struct MangoSelectorParser;

impl<'i> selectors::parser::Parser<'i> for MangoSelectorParser {
    type Impl = MangoSelectorImpl;
    type Error = selectors::parser::SelectorParseErrorKind;

    fn parse_slotted(&self) -> bool {
        true
    }

    fn parse_part(&self) -> bool {
        true
    }

    fn parse_nth_child_of(&self) -> bool {
        true
    }

    fn parse_is_and_where(&self) -> bool {
        true
    }

    fn parse_has(&self) -> bool {
        true
    }

    fn parse_parent_selector(&self) -> bool {
        true
    }

    fn parse_host(&self) -> bool {
        true
    }

    fn parse_non_ts_pseudo_class(
        &self,
        name: cssparser::CowRcStr<'i>,
    ) -> Result<NonTSPseudoClass, cssparser::ParseError<Self::Error>> {
        match name.as_ref() {
            "hover" | "active" | "focus" | "focus-visible" | "focus-within" | "disabled"
            | "enabled" | "checked" | "indeterminate" | "required" | "optional" | "valid"
            | "invalid" | "placeholder-shown" | "read-only" | "read-write" | "link" | "visited"
            | "any-link" | "target" | "target-within" | "popover-open" | "open" | "modal"
            | "fullscreen" | "picture-in-picture" | "host" | "defined" | "default" | "in-range"
            | "out-of-range" | "user-valid" | "user-invalid" | "autofill" | "-webkit-autofill" => {
                Ok(NonTSPseudoClass(name.to_string()))
            }
            _ => Err(cssparser::ParseError {
                kind: cssparser::ParseErrorKind::Custom(
                    selectors::parser::SelectorParseErrorKind::UnsupportedPseudoClassOrElement,
                ),
            }),
        }
    }

    fn parse_non_ts_functional_pseudo_class(
        &self,
        name: cssparser::CowRcStr<'i>,
        parser: &mut cssparser::Parser<'i>,
        _after_part: bool,
    ) -> Result<NonTSPseudoClass, cssparser::ParseError<Self::Error>> {
        match name.as_ref() {
            "lang" | "dir" | "state" | "host" | "host-context" => {
                let mut args = String::new();
                while let Ok(tok) = parser.next() {
                    args.push_str(&tok.to_css_string());
                }
                Ok(NonTSPseudoClass(format!("{}({})", name, args)))
            }
            _ => Err(cssparser::ParseError {
                kind: cssparser::ParseErrorKind::Custom(
                    selectors::parser::SelectorParseErrorKind::UnsupportedPseudoClassOrElement,
                ),
            }),
        }
    }

    fn parse_pseudo_element(
        &self,
        name: cssparser::CowRcStr<'i>,
    ) -> Result<PseudoElement, cssparser::ParseError<Self::Error>> {
        match name.as_ref() {
            "before"
            | "after"
            | "first-line"
            | "first-letter"
            | "marker"
            | "placeholder"
            | "selection"
            | "backdrop"
            | "file-selector-button"
            | "-webkit-input-placeholder"
            | "-moz-placeholder"
            | "-ms-input-placeholder"
            | "-moz-selection" => Ok(PseudoElement(name.to_string())),
            _ => Err(cssparser::ParseError {
                kind: cssparser::ParseErrorKind::Custom(
                    selectors::parser::SelectorParseErrorKind::UnsupportedPseudoClassOrElement,
                ),
            }),
        }
    }

    fn parse_functional_pseudo_element(
        &self,
        name: cssparser::CowRcStr<'i>,
        parser: &mut cssparser::Parser<'i>,
    ) -> Result<PseudoElement, cssparser::ParseError<Self::Error>> {
        match name.as_ref() {
            "part" | "slotted" => {
                let mut args = String::new();
                while let Ok(tok) = parser.next() {
                    args.push_str(&tok.to_css_string());
                }
                Ok(PseudoElement(format!("{}({})", name, args)))
            }
            _ => Err(cssparser::ParseError {
                kind: cssparser::ParseErrorKind::Custom(
                    selectors::parser::SelectorParseErrorKind::UnsupportedPseudoClassOrElement,
                ),
            }),
        }
    }
}

/// Precomputed Servo selector AST and ancestor hashes for fast Bloom-filter matching.
#[derive(Clone, Debug)]
pub struct ServoSelectorData {
    pub selector: selectors::parser::Selector<MangoSelectorImpl>,
    pub ancestor_hashes: selectors::parser::AncestorHashes,
}

impl ServoSelectorData {
    pub fn try_from_selector_str(sel_str: &str) -> Option<Self> {
        let list = parse_selector_list(sel_str).ok()?;
        let first = list.slice().first()?.clone();
        let ancestor_hashes = selectors::parser::AncestorHashes::new(
            &first,
            selectors::matching::QuirksMode::NoQuirks,
        );
        Some(Self {
            selector: first,
            ancestor_hashes,
        })
    }
}

#[inline]
pub fn is_css_ascii_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | '\x0C')
}

/// Parses a selector string using Servo's engine into `selectors::SelectorList`.
/// Relative selectors (starting with combinators `>` / `+` / `~`) automatically use `ParseRelative::ForScope`.
pub fn parse_selector_list(
    input: &str,
) -> Result<selectors::SelectorList<MangoSelectorImpl>, String> {
    let trimmed = input.trim_matches(is_css_ascii_whitespace);
    if trimmed.is_empty() {
        return Err("Empty selector".to_string());
    }
    let relative =
        if trimmed.starts_with('>') || trimmed.starts_with('+') || trimmed.starts_with('~') {
            selectors::parser::ParseRelative::ForScope
        } else {
            selectors::parser::ParseRelative::No
        };
    parse_selector_list_relative(trimmed, relative)
}

/// Parses standard non-relative selectors (for Element.matches / closest).
pub fn parse_selector_list_non_relative(
    input: &str,
) -> Result<selectors::SelectorList<MangoSelectorImpl>, String> {
    let trimmed = input.trim_matches(is_css_ascii_whitespace);
    if trimmed.is_empty() {
        return Err("Empty selector".to_string());
    }
    parse_selector_list_relative(trimmed, selectors::parser::ParseRelative::No)
}

/// Parses a selector string with explicit relative-parsing behavior.
pub fn parse_selector_list_relative(
    input: &str,
    relative: selectors::parser::ParseRelative,
) -> Result<selectors::SelectorList<MangoSelectorImpl>, String> {
    let trimmed = input.trim_matches(is_css_ascii_whitespace);
    if trimmed.is_empty() {
        return Err("Empty selector".to_string());
    }
    let mut parser = cssparser::Parser::new(trimmed);
    let list = selectors::SelectorList::parse(&MangoSelectorParser, &mut parser, relative)
        .map_err(|e| format!("{:?}", e))?;
    parser.expect_exhausted().map_err(|e| format!("{:?}", e))?;
    Ok(list)
}

/// Executes a closure with access to `SelectorCaches`.
pub fn with_selector_caches<R>(f: impl FnOnce(&mut selectors::matching::SelectorCaches) -> R) -> R {
    let mut caches = selectors::matching::SelectorCaches::default();
    f(&mut caches)
}

/// Matches a DOM element against a full `SelectorList` using Servo's engine.
pub fn matches_selector_list_servo(
    list: &selectors::SelectorList<MangoSelectorImpl>,
    node_id: NodeId,
    doc: &Document,
) -> bool {
    let elem = MangoElement { node_id, doc };
    with_selector_caches(|caches| {
        let mut context = MatchingContext::new(
            selectors::matching::MatchingMode::Normal,
            None,
            caches,
            selectors::matching::QuirksMode::NoQuirks,
            selectors::matching::NeedsSelectorFlags::No,
            selectors::matching::MatchingForInvalidation::No,
        );
        if let Some(scope_id) = crate::selectors::types::current_scope_root() {
            if let Some(node) = doc.get(scope_id) {
                context.scope_element = Some(selectors::OpaqueElement::new(node));
            }
        }
        if let Some(host_id) = crate::selectors::types::current_host_element() {
            if let Some(node) = doc.get(host_id) {
                context.current_host = Some(selectors::OpaqueElement::new(node));
            }
        }
        for sel in list.slice() {
            if selectors::matching::matches_selector(sel, 0, None, &elem, &mut context) {
                return true;
            }
        }
        false
    })
}

/// Traverses descendants of `current` in DOM tree order and returns the first element matching `list`.
pub fn find_first_matching_element_servo(
    doc: &Document,
    current: NodeId,
    list: &selectors::SelectorList<MangoSelectorImpl>,
) -> Option<NodeId> {
    for child in doc.children(current) {
        match child.data {
            NodeData::Element(_) => {
                if matches_selector_list_servo(list, child.id, doc) {
                    return Some(child.id);
                }
                if let Some(found) = find_first_matching_element_servo(doc, child.id, list) {
                    return Some(found);
                }
            }
            NodeData::DocumentFragment | NodeData::Document => {
                if let Some(found) = find_first_matching_element_servo(doc, child.id, list) {
                    return Some(found);
                }
            }
            _ => {}
        }
    }
    None
}

/// Traverses descendants of `current` in DOM tree order and collects all elements matching `list`.
pub fn collect_matching_elements_servo(
    doc: &Document,
    current: NodeId,
    list: &selectors::SelectorList<MangoSelectorImpl>,
    out: &mut Vec<NodeId>,
) {
    for child in doc.children(current) {
        match child.data {
            NodeData::Element(_) => {
                if matches_selector_list_servo(list, child.id, doc) {
                    out.push(child.id);
                }
                collect_matching_elements_servo(doc, child.id, list, out);
            }
            NodeData::DocumentFragment | NodeData::Document => {
                collect_matching_elements_servo(doc, child.id, list, out);
            }
            _ => {}
        }
    }
}

/// Matches a DOM element using Servo's selector matching engine and optional Bloom filter.
pub fn matches_selector_servo(
    selector: &selectors::parser::Selector<MangoSelectorImpl>,
    node_id: NodeId,
    doc: &Document,
    bloom_filter: Option<&BloomFilter>,
) -> bool {
    let elem = MangoElement { node_id, doc };
    with_selector_caches(|caches| {
        let mut context = MatchingContext::new(
            selectors::matching::MatchingMode::Normal,
            bloom_filter,
            caches,
            selectors::matching::QuirksMode::NoQuirks,
            selectors::matching::NeedsSelectorFlags::No,
            selectors::matching::MatchingForInvalidation::No,
        );
        if let Some(scope_id) = crate::selectors::types::current_scope_root() {
            if let Some(node) = doc.get(scope_id) {
                context.scope_element = Some(selectors::OpaqueElement::new(node));
            }
        }
        if let Some(host_id) = crate::selectors::types::current_host_element() {
            if let Some(node) = doc.get(host_id) {
                context.current_host = Some(selectors::OpaqueElement::new(node));
            }
        }
        selectors::matching::matches_selector(selector, 0, None, &elem, &mut context)
    })
}
