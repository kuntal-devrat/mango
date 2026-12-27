use mango_core::Rect;
use mango_css::parser::parse_stylesheet;
use mango_html::parse_html;

use crate::box_tree::{LayoutBox, build_box_tree};
use crate::dimensions::Dimensions;
use crate::float::FloatContext;
use crate::style_tree::build_style_tree;

use super::compute_taffy_flex_or_grid;

fn layout_with_taffy(html: &str, css: &str, cb_w: f32, cb_h: f32) -> LayoutBox {
    let doc = parse_html(html);
    let sheet = parse_stylesheet(css);
    let style_tree = build_style_tree(&doc, &[&sheet]).expect("failed to build style tree");
    let mut box_tree = build_box_tree(&style_tree);

    let cb = Dimensions::new(Rect::new(0.0, 0.0, cb_w, cb_h));
    let mut float_ctx = FloatContext::new();

    fn find_flex_or_grid_mut(node: &mut LayoutBox) -> Option<&mut LayoutBox> {
        if let Some(s) = &node.style
            && matches!(
                s.display,
                mango_css::values::Display::Flex
                    | mango_css::values::Display::InlineFlex
                    | mango_css::values::Display::Grid
                    | mango_css::values::Display::InlineGrid
            )
        {
            return Some(node);
        }
        for child in &mut node.children {
            if let Some(f) = find_flex_or_grid_mut(child) {
                return Some(f);
            }
        }
        None
    }

    let container = find_flex_or_grid_mut(&mut box_tree).expect("no flex or grid container found");
    let handled = compute_taffy_flex_or_grid(container, &cb, &mut float_ctx);
    assert!(handled, "Taffy layout failed to execute");
    container.clone()
}

#[test]
fn test_taffy_flex_row_distribution() {
    let html = r#"<div class="container"><div class="item">A</div><div class="item">B</div></div>"#;
    let css = r#"
        .container {
            display: flex;
            flex-direction: row;
            width: 400px;
            height: 100px;
            justify-content: space-between;
        }
        .item {
            width: 100px;
            height: 50px;
        }
    "#;

    let container = layout_with_taffy(html, css, 800.0, 600.0);
    assert_eq!(container.dimensions.content.size.width, 400.0);
    assert_eq!(container.dimensions.content.size.height, 100.0);

    // Item 1 placed at x = 0
    assert_eq!(container.children[0].dimensions.content.origin.x, 0.0);
    assert_eq!(container.children[0].dimensions.content.size.width, 100.0);

    // Item 2 placed at x = 300 with space-between (400 - 100 = 300)
    assert_eq!(container.children[1].dimensions.content.origin.x, 300.0);
    assert_eq!(container.children[1].dimensions.content.size.width, 100.0);
}

#[test]
fn test_taffy_flex_grow_and_gap() {
    let html = r#"<div class="container"><div class="item">A</div><div class="item">B</div></div>"#;
    let css = r#"
        .container {
            display: flex;
            flex-direction: row;
            width: 320px;
            height: 100px;
            column-gap: 20px;
        }
        .item {
            flex-grow: 1;
            flex-basis: 0px;
        }
    "#;

    let container = layout_with_taffy(html, css, 500.0, 500.0);
    // Remaining space: 320 - 20 (gap) = 300. Equal grow: 150 each.
    assert_eq!(container.children[0].dimensions.content.size.width, 150.0);
    assert_eq!(container.children[1].dimensions.content.size.width, 150.0);
    assert_eq!(container.children[1].dimensions.content.origin.x, 170.0);
}

#[test]
fn test_flex_rounding_seven_items() {
    let html = r#"<div class="container"><div></div><div></div><div></div><div></div><div></div><div></div><div class="last"></div></div>"#;
    let css = r#"
        body { margin: 0; }
        .container {
            display: flex;
            width: 55px;
        }
        .container > div {
            flex-grow: 1;
        }
    "#;
    let container = layout_with_taffy(html, css, 800.0, 600.0);
    let container_right = container.dimensions.border_box().right();
    let last = &container.children[6];
    let last_right = last.dimensions.border_box().right();
    println!("container_right: {container_right}, last_right: {last_right}");
    assert!(last_right <= container_right);
}

#[test]
fn test_taffy_grid_two_columns() {
    let html = r#"<div class="container"><div class="cell">1</div><div class="cell">2</div><div class="cell">3</div><div class="cell">4</div></div>"#;
    let css = r#"
        .container {
            display: grid;
            width: 400px;
            height: 200px;
            grid-template-columns: 150px 250px;
            grid-template-rows: 100px 100px;
        }
    "#;

    let grid = layout_with_taffy(html, css, 800.0, 600.0);
    assert_eq!(grid.dimensions.content.size.width, 400.0);
    assert_eq!(grid.dimensions.content.size.height, 200.0);

    // Cell 1: row 1, col 1 -> (0, 0), size 150x100
    assert_eq!(grid.children[0].dimensions.content.origin.x, 0.0);
    assert_eq!(grid.children[0].dimensions.content.origin.y, 0.0);
    assert_eq!(grid.children[0].dimensions.content.size.width, 150.0);

    // Cell 2: row 1, col 2 -> (150, 0), size 250x100
    assert_eq!(grid.children[1].dimensions.content.origin.x, 150.0);
    assert_eq!(grid.children[1].dimensions.content.origin.y, 0.0);
    assert_eq!(grid.children[1].dimensions.content.size.width, 250.0);

    // Cell 3: row 2, col 1 -> (0, 100), size 150x100
    assert_eq!(grid.children[2].dimensions.content.origin.x, 0.0);
    assert_eq!(grid.children[2].dimensions.content.origin.y, 100.0);

    // Cell 4: row 2, col 2 -> (150, 100), size 250x100
    assert_eq!(grid.children[3].dimensions.content.origin.x, 150.0);
    assert_eq!(grid.children[3].dimensions.content.origin.y, 100.0);
}

#[test]
fn test_taffy_grid_fr_units_and_gap() {
    let html = r#"<div class="container"><div class="col">A</div><div class="col">B</div></div>"#;
    let css = r#"
        .container {
            display: grid;
            width: 500px;
            height: 100px;
            grid-template-columns: 1fr 2fr;
            column-gap: 20px;
        }
    "#;

    let grid = layout_with_taffy(html, css, 800.0, 600.0);
    // 500 - 20 = 480. 1fr = 160, 2fr = 320.
    assert_eq!(grid.children[0].dimensions.content.size.width, 160.0);
    assert_eq!(grid.children[1].dimensions.content.size.width, 320.0);
    assert_eq!(grid.children[1].dimensions.content.origin.x, 180.0);
}

#[test]
fn test_taffy_flex_column_auto_margins_vertical_centering() {
    let html = r#"<div class="container"><div class="center-box">Search</div></div>"#;
    let css = r#"
        .container {
            display: flex;
            flex-direction: column;
            width: 800px;
            height: 600px;
        }
        .center-box {
            width: 400px;
            height: 100px;
            margin-top: auto;
            margin-bottom: auto;
        }
    "#;

    let flex = layout_with_taffy(html, css, 800.0, 600.0);
    let item = &flex.children[0];
    assert_eq!(item.dimensions.content.size.height, 100.0);
    // (600 - 100) / 2 = 250.0
    assert_eq!(item.dimensions.margin.top, 250.0);
    assert_eq!(item.dimensions.margin.bottom, 250.0);
    assert_eq!(item.dimensions.content.origin.y, 250.0);
}

#[test]
fn test_taffy_flex_min_height_100vh_and_footer_pinning() {
    let html = r#"<div class="container"><div class="main">Main</div><div class="footer">Footer</div></div>"#;
    let css = r#"
        .container {
            display: flex;
            flex-direction: column;
            width: 800px;
            min-height: 100vh;
        }
        .main {
            width: 800px;
            height: 100px;
        }
        .footer {
            width: 800px;
            height: 50px;
            margin-top: auto;
        }
    "#;

    // cb_h is 0.0 (simulating body or html with height auto)
    let flex = layout_with_taffy(html, css, 800.0, 0.0);
    assert!(flex.dimensions.content.size.height >= 600.0);

    let footer = &flex.children[1];
    assert_eq!(footer.dimensions.content.size.height, 50.0);
    // Footer with margin-top: auto pinned to bottom of 600px container: 600 - 50 = 550
    assert!(footer.dimensions.content.origin.y >= 550.0);
}

#[test]
fn test_taffy_flex_row_auto_margins_horizontal_centering() {
    let html = r#"<div class="container"><div class="item">Centered</div></div>"#;
    let css = r#"
        .container {
            display: flex;
            flex-direction: row;
            width: 500px;
            height: 100px;
        }
        .item {
            width: 200px;
            height: 50px;
            margin-left: auto;
            margin-right: auto;
        }
    "#;

    let flex = layout_with_taffy(html, css, 500.0, 100.0);
    let item = &flex.children[0];
    assert_eq!(item.dimensions.content.size.width, 200.0);
    // (500 - 200) / 2 = 150.0
    assert_eq!(item.dimensions.margin.left, 150.0);
    assert_eq!(item.dimensions.margin.right, 150.0);
    assert_eq!(item.dimensions.content.origin.x, 150.0);
}

#[test]
fn test_taffy_flex_child_with_min_height_and_positioned_descendants() {
    let html =
        r#"<div class="screen"><div class="sidebar"><div class="badge">Active</div></div></div>"#;
    let css = r#"
        .screen {
            display: flex;
            min-height: 100vh;
            width: 1000px;
        }
        .sidebar {
            position: relative;
            width: 260px;
            height: 100%;
        }
        .badge {
            position: absolute;
            top: 20px;
            left: 30px;
            width: 80px;
            height: 30px;
        }
    "#;

    let flex = layout_with_taffy(html, css, 1000.0, 0.0);
    let sidebar = &flex.children[0];
    assert!(flex.dimensions.content.size.height >= 600.0);
    assert_eq!(sidebar.dimensions.content.size.width, 260.0);
    assert!(sidebar.dimensions.content.size.height >= 600.0);

    let badge = &sidebar.children[0];
    assert_eq!(badge.dimensions.content.size.width, 80.0);
    assert_eq!(badge.dimensions.content.size.height, 30.0);
    assert_eq!(
        badge.dimensions.content.origin.y,
        sidebar.dimensions.content.origin.y + 20.0
    );
    assert_eq!(
        badge.dimensions.content.origin.x,
        sidebar.dimensions.content.origin.x + 30.0
    );
}
