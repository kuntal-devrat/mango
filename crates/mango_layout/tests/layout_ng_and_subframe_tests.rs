use mango_css::MediaEnvironment;
use mango_html::dom::NodeData;
use mango_layout::*;
use mango_paint::DisplayCommand;

#[test]
fn test_layout_boundary_detection_and_containment() {
    let html = r#"
        <div id="outer">
            <div id="boundary" style="contain: layout; width: 300px; height: 200px;">
                <p id="child">Hello World</p>
            </div>
            <div id="flow-node">
                <span id="flow-child">Text</span>
            </div>
        </div>
    "#;
    let doc = mango_html::parse_html(html);
    let env = MediaEnvironment::default();
    let styled_root = style_tree::build_style_tree(&doc, &[]).unwrap();
    let (root_box, _) = layout_styled_document_ref(&doc, &styled_root, &env, 0.0, 0.0);

    let boundary_id = doc.get_element_by_id("boundary").unwrap();
    let child_id = doc.get_element_by_id("child").unwrap();
    let flow_child_id = doc.get_element_by_id("flow-child").unwrap();

    let boundary_box = root_box.find_node(boundary_id).unwrap();
    assert!(
        boundary_box.is_layout_boundary(),
        "Box with contain: layout must be identified as layout boundary"
    );

    // Finding lowest layout boundary for a child inside #boundary
    let found_boundary = root_box.find_layout_boundary_for(child_id);
    assert_eq!(
        found_boundary,
        Some(boundary_id),
        "find_layout_boundary_for must find enclosing contain: layout root"
    );

    // Finding boundary for a node without layout containment should return None
    let unconstrained = root_box.find_layout_boundary_for(flow_child_id);
    assert_eq!(
        unconstrained, None,
        "Unconstrained flow nodes must not be layout boundaries"
    );
}

#[test]
fn test_subtree_scoped_incremental_layout() {
    let html = r#"
        <div id="page" style="width: 800px;">
            <div id="header" style="height: 50px;">Header</div>
            <div id="widget" style="contain: layout; width: 400px; height: 150px; overflow: hidden;">
                <p id="counter">Count: 0</p>
            </div>
            <div id="footer" style="height: 40px;">Footer</div>
        </div>
    "#;
    let mut doc = mango_html::parse_html(html);
    let env = MediaEnvironment::default();
    let styled_root = style_tree::build_style_tree(&doc, &[]).unwrap();
    let (mut root_box, _dl) = layout_styled_document_ref(&doc, &styled_root, &env, 0.0, 0.0);

    let widget_id = doc.get_element_by_id("widget").unwrap();
    let counter_id = doc.get_element_by_id("counter").unwrap();
    let footer_id = doc.get_element_by_id("footer").unwrap();

    let initial_footer_y = root_box
        .find_node(footer_id)
        .unwrap()
        .dimensions
        .content
        .origin
        .y;
    let initial_widget_origin = root_box
        .find_node(widget_id)
        .unwrap()
        .dimensions
        .content
        .origin;

    // Mutate text inside widget
    let text_node_id = doc.get(counter_id).unwrap().first_child.unwrap();
    if let Some(node) = doc.get_mut(text_node_id)
        && let NodeData::Text(ref mut t) = node.data
    {
        *t = "Count: 99999 (Long Updated Value)".to_string();
    }

    // Invalidate style tree
    let updated_style_root = style_tree::build_style_tree(&doc, &[]).unwrap();

    // Re-layout dirty subtree in-place!
    let success =
        relayout_subtree_in_place(&mut root_box, widget_id, &doc, &updated_style_root, &env);
    assert!(
        success,
        "relayout_subtree_in_place must succeed for layout boundary"
    );

    // The widget's outer origin must remain strictly unchanged
    let updated_widget = root_box.find_node(widget_id).unwrap();
    assert_eq!(
        updated_widget.dimensions.content.origin, initial_widget_origin,
        "Subtree relayout must not alter boundary container origin"
    );

    // The surrounding document (footer) must remain untouched
    let updated_footer_y = root_box
        .find_node(footer_id)
        .unwrap()
        .dimensions
        .content
        .origin
        .y;
    assert_eq!(
        updated_footer_y, initial_footer_y,
        "Surrounding document layout must remain completely unaffected"
    );

    // The counter text inside widget must be updated
    let updated_counter = root_box.find_node(counter_id).unwrap();
    assert!(
        updated_counter
            .children
            .iter()
            .any(|c| c.text().unwrap_or("").contains("99999")),
        "Widget inner text must reflect the subtree-scoped relayout"
    );
}

#[test]
fn test_subframe_live_compositing_and_clipping() {
    clear_subframe_cache();

    // Register live subframe HTML for a simulated external URL
    let iframe_url = "https://www.google.com/recaptcha/api2/anchor";
    let subframe_html = r#"
        <div id="recaptcha-anchor" style="background-color: rgb(240, 240, 240); padding: 10px;">
            <button id="recaptcha-btn">I'm not a robot</button>
        </div>
    "#;
    register_subframe_html(iframe_url.to_string(), subframe_html.to_string());

    let parent_html = format!(
        r#"
        <div id="container" style="padding: 20px;">
            <iframe id="captcha-frame" src="{}" style="width: 300px; height: 100px; border: 1px solid black;"></iframe>
        </div>
        "#,
        iframe_url
    );
    let doc = mango_html::parse_html(&parent_html);
    let env = MediaEnvironment::default();
    let styled_root = style_tree::build_style_tree(&doc, &[]).unwrap();
    let (root_box, display_list) = layout_styled_document_ref(&doc, &styled_root, &env, 0.0, 0.0);

    let frame_id = doc.get_element_by_id("captcha-frame").unwrap();
    let frame_box = root_box.find_node(frame_id).unwrap();

    // Verify subframe inner boxes were constructed
    assert!(
        !frame_box.children.is_empty(),
        "Live subframe must construct child box tree instead of remaining empty"
    );

    // Verify subframe child coordinates were translated into the iframe content box
    let subframe_root = &frame_box.children[0];
    assert!(
        subframe_root.dimensions.content.origin.x >= frame_box.dimensions.content.origin.x,
        "Subframe content X ({}) must be >= iframe origin X ({})",
        subframe_root.dimensions.content.origin.x,
        frame_box.dimensions.content.origin.x
    );
    assert!(
        subframe_root.dimensions.content.origin.y >= frame_box.dimensions.content.origin.y,
        "Subframe content Y ({}) must be >= iframe origin Y ({})",
        subframe_root.dimensions.content.origin.y,
        frame_box.dimensions.content.origin.y
    );

    // Verify display list:
    // 1. Must draw white background
    let has_bg = display_list
        .iter()
        .any(|cmd| matches!(cmd, DisplayCommand::FillRect { .. }));
    assert!(has_bg, "Iframe must render viewport background FillRect");

    // 2. Must NOT render static placeholder embed card
    let has_placeholder_card = display_list.iter().any(|cmd| {
        if let DisplayCommand::DrawText { text, .. } = cmd {
            text.contains("Embedded Frame") || text.contains("sandbox")
        } else {
            false
        }
    });
    assert!(
        !has_placeholder_card,
        "Live composited iframe must not render static placeholder card"
    );

    // 3. Must render the live subframe button text
    let has_live_button = display_list.iter().any(|cmd| {
        if let DisplayCommand::DrawText { text, .. } = cmd {
            text.contains("I'm not a robot")
        } else {
            false
        }
    });
    assert!(
        has_live_button,
        "Display list must include live subframe content ('I'm not a robot')"
    );

    clear_subframe_cache();
}
