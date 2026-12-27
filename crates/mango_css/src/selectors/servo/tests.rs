use super::*;

#[test]
fn test_servo_selector_parsing_and_matching() {
    let mut doc = Document::new();
    let body = doc.create_element("body", vec![]);
    let div = doc.create_element(
        "div",
        vec![
            ("class".into(), "card main".to_string()),
            ("id".into(), "hero".to_string()),
        ],
    );
    let span = doc.create_element("span", vec![("data-active".into(), "true".to_string())]);
    doc.append_child(body, div);
    doc.append_child(div, span);

    let list = parse_selector_list("div.card#hero > span[data-active='true']").unwrap();
    assert_eq!(list.slice().len(), 1);
    let sel = &list.slice()[0];
    assert!(matches_selector_servo(sel, span, &doc, None));
    assert!(!matches_selector_servo(sel, div, &doc, None));

    let fail_list = parse_selector_list("div.nonexistent").unwrap();
    assert!(!matches_selector_servo(
        &fail_list.slice()[0],
        div,
        &doc,
        None
    ));

    // Test BloomFilter fast ancestor rejection:
    let mut filter = BloomFilter::default();
    let body_elem = MangoElement {
        node_id: body,
        doc: &doc,
    };
    let div_elem = MangoElement {
        node_id: div,
        doc: &doc,
    };
    body_elem.add_element_unique_hashes(&mut filter);
    div_elem.add_element_unique_hashes(&mut filter);

    assert!(matches_selector_servo(sel, span, &doc, Some(&filter)));

    // An empty filter should fast-reject selector with ancestor requirements
    let empty_filter = BloomFilter::default();
    let hashes =
        selectors::parser::AncestorHashes::new(sel, selectors::matching::QuirksMode::NoQuirks);
    let mut caches = selectors::matching::SelectorCaches::default();
    let mut ctx = MatchingContext::new(
        selectors::matching::MatchingMode::Normal,
        Some(&empty_filter),
        &mut caches,
        selectors::matching::QuirksMode::NoQuirks,
        selectors::matching::NeedsSelectorFlags::No,
        selectors::matching::MatchingForInvalidation::No,
    );
    let matched = selectors::matching::matches_selector(
        sel,
        0,
        Some(&hashes),
        &MangoElement {
            node_id: span,
            doc: &doc,
        },
        &mut ctx,
    );
    assert!(
        !matched,
        "BloomFilter must fast-reject selector when ancestors are not present in filter"
    );

    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<selectors::parser::Selector<MangoSelectorImpl>>();
    assert_send_sync::<selectors::parser::AncestorHashes>();
}

#[test]
fn test_namespaced_attribute_case_insensitive_name() {
    let doc = mango_html::parse_html(
        "<div id='attr-presence'><span title='x' id='attr-presence-i1'></span></div>",
    );
    let list = parse_selector_list_non_relative("#attr-presence [*|TiTlE]").unwrap();
    let mut out = Vec::new();
    collect_matching_elements_servo(&doc, doc.root(), &list, &mut out);
    assert_eq!(out.len(), 1);

    let list = parse_selector_list_non_relative("#attr-presence [|title]").unwrap();
    let mut out = Vec::new();
    collect_matching_elements_servo(&doc, doc.root(), &list, &mut out);
    assert_eq!(out.len(), 1);
}

#[test]
fn test_underscore_tag_selector() {
    let sel = parse_selector_list_non_relative("data > _g > b");
    let doc = mango_html::parse_html("<data><_g><b>hey</b></_g></data>");
    let list = sel.unwrap();
    let mut out = Vec::new();
    collect_matching_elements_servo(&doc, doc.root(), &list, &mut out);
    assert_eq!(out.len(), 1);
}

#[test]
fn test_ancestor_filter_stack_and_64bit_mask() {
    let mut doc = Document::new();
    let html = doc.create_element("html", vec![]);
    let body = doc.create_element("body", vec![("class".into(), "dark".to_string())]);
    let main = doc.create_element("main", vec![("id".into(), "app".to_string())]);
    let p = doc.create_element("p", vec![]);
    doc.append_child(html, body);
    doc.append_child(body, main);
    doc.append_child(main, p);

    let mut af = crate::cascade::AncestorFilter::new();
    assert_eq!(af.fast_mask(), 0);

    af.push(&doc, html);
    let mask_html = af.fast_mask();
    assert_ne!(mask_html, 0);

    af.push(&doc, body);
    let mask_body = af.fast_mask();
    assert_ne!(mask_body, mask_html);

    af.push(&doc, main);
    let mask_main = af.fast_mask();
    assert_ne!(mask_main, mask_body);

    // Pop main
    af.pop(&doc, main);
    assert_eq!(af.fast_mask(), mask_body);

    // Pop body
    af.pop(&doc, body);
    assert_eq!(af.fast_mask(), mask_html);

    // Pop html
    af.pop(&doc, html);
    assert_eq!(af.fast_mask(), 0);
}
