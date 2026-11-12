#![allow(clippy::field_reassign_with_default)]

use mango_core::Rect;
use mango_css::parser::parse_stylesheet;
use mango_css::values::{Length, ObjectFit};
use mango_html::parse_html;
use mango_layout::block_flow::layout_block;
use mango_layout::box_model::BoxType;
use mango_layout::box_tree::build_box_tree;
use mango_layout::dimensions::Dimensions;
use mango_layout::display_list::build_display_list;
use mango_layout::float::FloatContext;
use mango_layout::style_tree::build_style_tree;
use mango_render::display_list::DisplayCommand;

#[test]
fn test_image_with_only_width_maintains_aspect_ratio() {
    let mut img_box = mango_layout::box_tree::LayoutBox::new(
        BoxType::ReplacedElement {
            intrinsic_width: 800.0,
            intrinsic_height: 400.0, // 2:1 aspect ratio
            pixels: vec![].into(),
        },
        None,
    );
    let mut style = mango_css::ComputedStyle::default();
    style.width = Length::Px(300.0);
    style.height = Length::Auto;
    img_box.style = Some(style.into());

    let cb = Dimensions::new(Rect::new(0.0, 0.0, 1000.0, 800.0));
    let mut float_ctx = FloatContext::new();
    layout_block(&mut img_box, &cb, &mut float_ctx);

    assert_eq!(img_box.dimensions.content.width(), 300.0);
    assert_eq!(
        img_box.dimensions.content.height(),
        150.0,
        "300 / 2.0 = 150"
    );
}

#[test]
fn test_image_with_only_height_maintains_aspect_ratio() {
    let mut img_box = mango_layout::box_tree::LayoutBox::new(
        BoxType::ReplacedElement {
            intrinsic_width: 600.0,
            intrinsic_height: 200.0, // 3:1 aspect ratio
            pixels: vec![].into(),
        },
        None,
    );
    let mut style = mango_css::ComputedStyle::default();
    style.width = Length::Auto;
    style.height = Length::Px(100.0);
    img_box.style = Some(style.into());

    let cb = Dimensions::new(Rect::new(0.0, 0.0, 1000.0, 800.0));
    let mut float_ctx = FloatContext::new();
    layout_block(&mut img_box, &cb, &mut float_ctx);

    assert_eq!(img_box.dimensions.content.height(), 100.0);
    assert_eq!(img_box.dimensions.content.width(), 300.0, "100 * 3.0 = 300");
}

#[test]
fn test_css_aspect_ratio_overrides_intrinsic() {
    let mut img_box = mango_layout::box_tree::LayoutBox::new(
        BoxType::ReplacedElement {
            intrinsic_width: 800.0,
            intrinsic_height: 800.0, // 1:1 intrinsic
            pixels: vec![].into(),
        },
        None,
    );
    let mut style = mango_css::ComputedStyle::default();
    style.rare_box_mut().aspect_ratio = Some(16.0 / 9.0); // 16:9 CSS override
    style.width = Length::Px(320.0);
    style.height = Length::Auto;
    img_box.style = Some(style.into());

    let cb = Dimensions::new(Rect::new(0.0, 0.0, 1000.0, 800.0));
    let mut float_ctx = FloatContext::new();
    layout_block(&mut img_box, &cb, &mut float_ctx);

    assert_eq!(img_box.dimensions.content.width(), 320.0);
    assert!(
        (img_box.dimensions.content.height() - 180.0).abs() < 1.0,
        "320 / (16/9) = 180"
    );
}

#[test]
fn test_svg_viewbox_intrinsic_sizing() {
    let html = r#"<svg viewBox="0 0 400 200"></svg>"#;
    let css = r#"svg { width: 200px; height: auto; }"#;
    let doc = parse_html(html);
    let sheet = parse_stylesheet(css);
    let style_tree = build_style_tree(&doc, &[&sheet]).expect("failed to build style tree");
    let mut box_tree = build_box_tree(&style_tree);

    let cb = Dimensions::new(Rect::new(0.0, 0.0, 800.0, 600.0));
    let mut float_ctx = FloatContext::new();
    layout_block(&mut box_tree, &cb, &mut float_ctx);

    fn find_tag<'a>(
        node: &'a mango_layout::box_tree::LayoutBox,
        tag: &str,
    ) -> Option<&'a mango_layout::box_tree::LayoutBox> {
        if node.tag_name.as_deref() == Some(tag) {
            return Some(node);
        }
        for child in &node.children {
            if let Some(found) = find_tag(child, tag) {
                return Some(found);
            }
        }
        None
    }

    let svg_box = find_tag(&box_tree, "svg").expect("svg box found in tree");

    assert_eq!(svg_box.dimensions.content.width(), 200.0);
    assert_eq!(
        svg_box.dimensions.content.height(),
        100.0,
        "viewBox 400x200 (2:1) preserves height = 100 for width = 200"
    );
}

#[test]
fn test_object_fit_and_object_position_display_commands() {
    let mut img_box = mango_layout::box_tree::LayoutBox::new(
        BoxType::ReplacedElement {
            intrinsic_width: 200.0,
            intrinsic_height: 100.0, // 2:1 natural
            pixels: vec![0; 200 * 100 * 4].into(),
        },
        None,
    );
    // Container box: 100x100 (1:1 aspect ratio)
    img_box.dimensions.content = Rect::new(0.0, 0.0, 100.0, 100.0);

    // 1. object-fit: contain (with 50% 50% center)
    let mut style_contain = mango_css::ComputedStyle::default();
    style_contain.rare_box_mut().object_fit = ObjectFit::Contain;
    img_box.style = Some(style_contain.into());

    let dl_contain = build_display_list(&img_box);
    let cmd = dl_contain
        .iter()
        .find(|c| matches!(c, DisplayCommand::DrawImage { .. }));
    assert!(cmd.is_some());
    if let Some(DisplayCommand::DrawImage {
        width, height, y, ..
    }) = cmd
    {
        assert_eq!(*width, 100.0);
        assert_eq!(*height, 50.0);
        assert_eq!(
            *y, 25.0,
            "Centered vertically in 100px height: (100 - 50)/2 = 25"
        );
    }

    // 2. object-fit: cover (emits PushClip)
    let mut style_cover = mango_css::ComputedStyle::default();
    style_cover.rare_box_mut().object_fit = ObjectFit::Cover;
    img_box.style = Some(style_cover.into());

    let dl_cover = build_display_list(&img_box);
    let has_clip = dl_cover
        .iter()
        .any(|c| matches!(c, DisplayCommand::PushClip { .. }));
    assert!(has_clip, "Cover must emit PushClip");
    let cmd_cover = dl_cover
        .iter()
        .find(|c| matches!(c, DisplayCommand::DrawImage { .. }));
    if let Some(DisplayCommand::DrawImage {
        width, height, x, ..
    }) = cmd_cover
    {
        assert_eq!(*width, 200.0);
        assert_eq!(*height, 100.0);
        assert_eq!(
            *x, -50.0,
            "Centered horizontally overflow: (100 - 200)/2 = -50"
        );
    }

    // 3. object-fit: scale-down and custom object-position: 0% 0% (top-left)
    let mut style_pos = mango_css::ComputedStyle::default();
    style_pos.rare_box_mut().object_fit = ObjectFit::Contain;
    style_pos.rare_box_mut().object_position = (Length::Percent(0.0), Length::Percent(0.0));
    img_box.style = Some(style_pos.into());

    let dl_pos = build_display_list(&img_box);
    let cmd_pos = dl_pos
        .iter()
        .find(|c| matches!(c, DisplayCommand::DrawImage { .. }));
    if let Some(DisplayCommand::DrawImage {
        x,
        y,
        width,
        height,
        ..
    }) = cmd_pos
    {
        assert_eq!(*width, 100.0);
        assert_eq!(*height, 50.0);
        assert_eq!(*x, 0.0, "Positioned at top-left x=0");
        assert_eq!(*y, 0.0, "Positioned at top-left y=0");
    }
}

#[test]
fn test_google_z1asce_svg_dimensions() {
    let html = r#"
    <style>
      .z1asCe { display: inline-block; fill: currentColor; height: 24px; line-height: 24px; position: relative; width: 24px; }
      .z1asCe svg { display: block; height: 100%; width: 100%; }
    </style>
    <div style="width: 600px; height: 100px;">
      <span class="z1asCe" style="height:20px;line-height:20px;width:20px">
        <svg focusable="false" aria-hidden="true" xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960">
          <path d="M647-440H160v-80H647L423-744l57-56L800-480L480-160l-57-56L647-440Z"></path>
        </svg>
      </span>
    </div>
    "#;
    let doc = parse_html(html);
    let sheets = mango_layout::extract_style_elements(&doc);
    let sheet_refs: Vec<&mango_css::parser::Stylesheet> = sheets.iter().collect();
    let styled = build_style_tree(&doc, &sheet_refs).unwrap();
    let mut box_tree = build_box_tree(&styled);
    let cb = Dimensions::new(Rect::new(0.0, 0.0, 1024.0, 768.0));
    let mut float_ctx = FloatContext::new();
    layout_block(&mut box_tree, &cb, &mut float_ctx);

    let dl = build_display_list(&box_tree);
    let mut found_svg = false;
    for cmd in dl {
        if let DisplayCommand::DrawImage { width, height, .. } = cmd {
            println!("CMD DRAW IMAGE dims: width={}, height={}", width, height);
            assert!(
                width <= 24.0,
                "SVG in .z1asCe must not exceed container width! width={}",
                width
            );
            assert!(
                height <= 24.0,
                "SVG in .z1asCe must not exceed container height! height={}",
                height
            );
            found_svg = true;
        }
    }
    assert!(found_svg, "SVG DrawImage command should be in display list");
}
