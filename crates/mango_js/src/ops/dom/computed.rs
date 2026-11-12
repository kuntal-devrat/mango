//! Computed style extraction and formatting op.

use deno_core::{OpState, op2};
use mango_html::dom::{NodeData, NodeId, node_id_from_js};

use super::computed_format::*;
use crate::dom_bindings::{LayoutBounds, LayoutMargins, SharedDocument};

#[op2]
#[serde]
pub fn op_mango_get_computed_style(
    state: &mut OpState,
    node_id: u32,
    viewport_width: Option<f64>,
    viewport_height: Option<f64>,
) -> std::collections::HashMap<String, String> {
    crate::ops::dom::query::ensure_layout_up_to_date(state);
    use std::collections::HashMap;

    let doc = match state.try_borrow::<SharedDocument>() {
        Some(d) => d.clone(),
        None => return HashMap::new(),
    };
    let d = doc.borrow();
    let nid = node_id_from_js(node_id);
    if d.get(nid).is_none() {
        return HashMap::new();
    }

    fn collect_styles_recursive(
        d: &mango_html::dom::Document,
        curr: NodeId,
        out: &mut Vec<mango_css::parser::Stylesheet>,
    ) {
        for child in d.children(curr) {
            if let NodeData::Element(el) = &child.data {
                if el.tag_name.eq_ignore_ascii_case("noscript") {
                    continue;
                }
                if el.tag_name.eq_ignore_ascii_case("style") {
                    let css_text = d.text_content(child.id);
                    if !css_text.trim().is_empty() {
                        let mut sheet = mango_css::parser::parse_stylesheet(&css_text);
                        let base_dir = mango_css::current_document_base_dir();
                        sheet.resolve_imports(base_dir.as_deref(), None);
                        sheet.scoping_element = d
                            .get_enclosing_shadow_root(child.id)
                            .and_then(|sr| d.get_host_for_shadow_root(sr));
                        sheet.owner_parent = child.parent;
                        out.push(sheet);
                    }
                }
            }
            collect_styles_recursive(d, child.id, out);
        }
    }

    let mut root_of_nid = nid;
    while let Some(parent) = d.get(root_of_nid).and_then(|n| n.parent) {
        root_of_nid = parent;
    }

    let root_is_doc = root_of_nid == d.root();
    let cached_sheets = state
        .try_borrow::<crate::dom_bindings::CachedStylesheets>()
        .cloned();

    let vp_w = viewport_width.unwrap_or(1280.0) as f32;
    let vp_h = viewport_height.unwrap_or(900.0) as f32;

    let cs;
    let cs_borrow;
    let local_index;
    let author_index: &mango_css::RuleIndex = if root_is_doc && cached_sheets.is_some() {
        cs = cached_sheets.unwrap();
        if cs.borrow().is_none() {
            let mut collected = Vec::new();
            collect_styles_recursive(&d, d.root(), &mut collected);
            for text in &d.adopted_stylesheets {
                let mut sheet = mango_css::parser::parse_stylesheet(text);
                let base_dir = mango_css::current_document_base_dir();
                sheet.resolve_imports(base_dir.as_deref(), None);
                sheet.scoping_element = None;
                sheet.owner_parent = Some(d.root());
                collected.push(sheet);
            }
            let psi = mango_css::PageStyleIndex::from_stylesheets_with_size(collected, vp_w, vp_h);
            *cs.borrow_mut() = Some(psi);
        }
        cs_borrow = cs.borrow();
        cs_borrow.as_ref().unwrap().index()
    } else {
        let mut local_sheets = Vec::new();
        collect_styles_recursive(&d, root_of_nid, &mut local_sheets);
        for text in &d.adopted_stylesheets {
            let mut sheet = mango_css::parser::parse_stylesheet(text);
            let base_dir = mango_css::current_document_base_dir();
            sheet.resolve_imports(base_dir.as_deref(), None);
            sheet.scoping_element = None;
            sheet.owner_parent = Some(d.root());
            local_sheets.push(sheet);
        }
        local_index =
            mango_css::PageStyleIndex::from_stylesheets_with_size(local_sheets, vp_w, vp_h);
        local_index.index()
    };

    let node_elem = d.get(nid).and_then(|n| match &n.data {
        NodeData::Element(el) => Some(el),
        _ => None,
    });

    let shadow_root_id = node_elem
        .and_then(|el| el.shadow_root)
        .or_else(|| {
            d.get(nid)
                .and_then(|n| n.parent)
                .and_then(|pid| d.get(pid))
                .and_then(|pn| match &pn.data {
                    NodeData::Element(pe) => pe.shadow_root,
                    _ => None,
                })
        })
        .or_else(|| d.get_enclosing_shadow_root(nid));

    let mut shadow_sheets = Vec::new();
    if let Some(sr_id) = shadow_root_id {
        collect_styles_recursive(&d, sr_id, &mut shadow_sheets);
        if let Some(adopted) = d.shadow_adopted_stylesheets.get(&sr_id) {
            let host_id = d.get_host_for_shadow_root(sr_id);
            for text in adopted {
                let mut sheet = mango_css::parser::parse_stylesheet(text);
                sheet.resolve_imports(None, None);
                sheet.scoping_element = host_id;
                sheet.owner_parent = host_id;
                shadow_sheets.push(sheet);
            }
        }
    }
    let shadow_refs: Vec<&mango_css::parser::Stylesheet> = shadow_sheets.iter().collect();
    let mut shadow_order = 50000;
    let shadow_index = if !shadow_refs.is_empty() {
        Some(mango_css::cascade::RuleIndex::from_stylesheets(
            &shadow_refs,
            mango_css::cascade::Origin::Author,
            &mut shadow_order,
        ))
    } else {
        None
    };

    let mut ancestors = Vec::new();
    let mut curr = d.get(nid).and_then(|n| n.parent);
    while let Some(pid) = curr {
        if d.get(pid)
            .map(|n| matches!(n.data, mango_html::dom::NodeData::Element(_)))
            .unwrap_or(false)
        {
            ancestors.push(pid);
        }
        curr = d.get(pid).and_then(|n| n.parent);
    }
    ancestors.reverse();

    let mut current_parent_style: Option<mango_css::computed::ComputedStyle> = None;
    for anc in ancestors {
        let s = mango_css::compute_style_with_index(
            anc,
            &d,
            &author_index,
            current_parent_style.as_ref(),
        );
        current_parent_style = Some(s);
    }
    let parent_style = current_parent_style;

    let container_w = author_index
        .find_container_size_for_node(nid, &d, None)
        .map(|(w, _)| w)
        .unwrap_or(100.0);
    mango_css::set_context_container_size(container_w);

    let style = mango_css::compute_style_with_shadow_index(
        nid,
        &d,
        &author_index,
        shadow_index.as_ref(),
        parent_style.as_ref(),
    );

    // Determine containing block width for resolving percentage margins/paddings
    let mut cb_w: Option<f32> = None;
    let is_abspos = matches!(
        style.position,
        mango_css::values::Position::Absolute | mango_css::values::Position::Fixed
    );

    let mut curr_ancestor = d.get(nid).and_then(|n| n.parent);
    while let Some(anc_id) = curr_ancestor {
        let anc_style = mango_css::compute_style_with_index(anc_id, &d, &author_index, None);
        let is_cb = if is_abspos {
            anc_style.position != mango_css::values::Position::Static
                || !anc_style.transform().is_identity()
                || anc_style.will_change()
                || anc_style
                    .will_change_properties()
                    .iter()
                    .any(|p| p == "transform" || p == "perspective")
        } else {
            true
        };

        if is_cb {
            if let Some(bounds) = state.try_borrow::<LayoutBounds>() {
                if let Some(rect) = bounds.borrow().get(&anc_id.raw()) {
                    if rect[2] > 0.0 {
                        cb_w = Some(rect[2]);
                        break;
                    }
                }
            }
            if let mango_css::values::Length::Px(px) = anc_style.width {
                if px > 0.0 {
                    cb_w = Some(px);
                    break;
                }
            }
            if !is_abspos {
                break;
            }
        }
        curr_ancestor = d.get(anc_id).and_then(|n| n.parent);
    }

    if cb_w.is_none() {
        let mut curr = d.get(nid).and_then(|n| n.parent);
        while let Some(anc_id) = curr {
            let anc_style = mango_css::compute_style_with_index(anc_id, &d, &author_index, None);
            if let mango_css::values::Length::Px(px) = anc_style.width {
                if px > 0.0 {
                    cb_w = Some(px);
                    break;
                }
            }
            curr = d.get(anc_id).and_then(|n| n.parent);
        }
    }

    let mut map = HashMap::new();

    // Color & Background Color
    map.insert("color".to_string(), format_css_color(&style.color));
    map.insert(
        "background-color".to_string(),
        format_css_color(&style.background_color),
    );

    // Display
    let display_str = match style.display {
        mango_css::values::Display::None => "none",
        mango_css::values::Display::Block => "block",
        mango_css::values::Display::Inline => "inline",
        mango_css::values::Display::InlineBlock => "inline-block",
        mango_css::values::Display::Flex => "flex",
        mango_css::values::Display::InlineFlex => "inline-flex",
        mango_css::values::Display::Grid => "grid",
        mango_css::values::Display::InlineGrid => "inline-grid",
        mango_css::values::Display::Table => "table",
        mango_css::values::Display::TableRow => "table-row",
        mango_css::values::Display::TableCell => "table-cell",
        mango_css::values::Display::ListItem => "list-item",
        _ => "block",
    };
    map.insert("display".to_string(), display_str.to_string());

    // Visibility
    let vis_str = match style.visibility {
        mango_css::values::Visibility::Visible => "visible",
        mango_css::values::Visibility::Hidden => "hidden",
        mango_css::values::Visibility::Collapse => "collapse",
    };
    map.insert("visibility".to_string(), vis_str.to_string());

    // Opacity
    map.insert("opacity".to_string(), style.opacity.to_string());

    // Font size & family & weight & line height
    map.insert("font-size".to_string(), format!("{}px", style.font_size));
    map.insert("font-family".to_string(), style.font_family.clone());
    map.insert(
        "font-weight".to_string(),
        format!("{}", style.font_weight.to_number()),
    );
    if let Some(lh) = style.line_height {
        map.insert("line-height".to_string(), format!("{}px", lh));
    } else {
        map.insert("line-height".to_string(), "normal".to_string());
    }

    let ws_str = match style.white_space {
        mango_css::values::WhiteSpace::Normal => "normal",
        mango_css::values::WhiteSpace::Nowrap => "nowrap",
        mango_css::values::WhiteSpace::Pre => "pre",
        mango_css::values::WhiteSpace::PreWrap => "pre-wrap",
        mango_css::values::WhiteSpace::PreLine => "pre-line",
        mango_css::values::WhiteSpace::BreakSpaces => "break-spaces",
    };
    map.insert("white-space".to_string(), ws_str.to_string());
    map.insert("whiteSpace".to_string(), ws_str.to_string());

    // Text decoration & typography
    let td_line = style.text_decoration.to_css_string();
    let td_style = style.text_decoration_style().as_str().to_string();
    let td_color = format_css_color(&style.resolved_text_decoration_color());
    let td_thickness = match &style.text_decoration_thickness() {
        mango_css::values::TextDecorationThickness::Auto => "auto".to_string(),
        mango_css::values::TextDecorationThickness::FromFont => "from-font".to_string(),
        mango_css::values::TextDecorationThickness::Length(l) => {
            format_css_length(l, style.font_size, style.root_font_size, None)
        }
    };
    map.insert("text-decoration-line".to_string(), td_line.clone());
    map.insert("text-decoration-style".to_string(), td_style.clone());
    map.insert("text-decoration-color".to_string(), td_color.clone());
    map.insert(
        "text-decoration-thickness".to_string(),
        td_thickness.clone(),
    );

    let td_shorthand = if td_line == "none"
        && td_thickness == "auto"
        && td_style == "solid"
        && style.text_decoration_color().is_none()
    {
        "none".to_string()
    } else {
        let mut parts = Vec::new();
        if td_line != "none" {
            parts.push(td_line);
        }
        if td_thickness != "auto" {
            parts.push(td_thickness);
        }
        if td_style != "solid" {
            parts.push(td_style);
        }
        if style.text_decoration_color().is_some() {
            parts.push(td_color);
        }
        if parts.is_empty() {
            "none".to_string()
        } else {
            parts.join(" ")
        }
    };
    map.insert("text-decoration".to_string(), td_shorthand);

    // Position & Insets
    // CSS Position 4 § 3: When an element is in the top layer, its position property
    // computes to absolute (unless its specified value is fixed).
    let is_top_layer = node_elem
        .map(|el| el.get_attribute("data-mango-modal") == Some("true"))
        .unwrap_or(false);
    let pos_str = if is_top_layer && style.position != mango_css::values::Position::Fixed {
        "absolute"
    } else {
        match style.position {
            mango_css::values::Position::Static => "static",
            mango_css::values::Position::Relative => "relative",
            mango_css::values::Position::Absolute => "absolute",
            mango_css::values::Position::Fixed => "fixed",
            mango_css::values::Position::Sticky => "sticky",
        }
    };
    map.insert("position".to_string(), pos_str.to_string());
    let top_str = format_css_length(&style.top, style.font_size, style.root_font_size, None);
    let right_str = format_css_length(&style.right, style.font_size, style.root_font_size, None);
    let bottom_str = format_css_length(&style.bottom, style.font_size, style.root_font_size, None);
    let left_str = format_css_length(&style.left, style.font_size, style.root_font_size, None);
    map.insert("top".to_string(), top_str.clone());
    map.insert("right".to_string(), right_str.clone());
    map.insert("bottom".to_string(), bottom_str.clone());
    map.insert("left".to_string(), left_str.clone());

    let ibs_len = style.inset_block_start().unwrap_or(style.top);
    let ibe_len = style.inset_block_end().unwrap_or(style.bottom);
    let iis_len = style.inset_inline_start().unwrap_or(style.left);
    let iie_len = style.inset_inline_end().unwrap_or(style.right);

    let ibs_str = format_css_length(&ibs_len, style.font_size, style.root_font_size, None);
    let ibe_str = format_css_length(&ibe_len, style.font_size, style.root_font_size, None);
    let iis_str = format_css_length(&iis_len, style.font_size, style.root_font_size, None);
    let iie_str = format_css_length(&iie_len, style.font_size, style.root_font_size, None);

    map.insert("inset-block-start".to_string(), ibs_str);
    map.insert("inset-block-end".to_string(), ibe_str);
    map.insert("inset-inline-start".to_string(), iis_str);
    map.insert("inset-inline-end".to_string(), iie_str);
    let inset_shorthand = serialize_4_box(&top_str, &right_str, &bottom_str, &left_str);
    map.insert("inset".to_string(), inset_shorthand);
    map.insert("overlay".to_string(), "none".to_string());

    // Float & Clear & Z-Index
    let float_str = match style.float {
        mango_css::values::Float::None => "none",
        mango_css::values::Float::Left => "left",
        mango_css::values::Float::Right => "right",
        mango_css::values::Float::InlineStart => "inline-start",
        mango_css::values::Float::InlineEnd => "inline-end",
    };
    map.insert("float".to_string(), float_str.to_string());

    let clear_str = match style.clear {
        mango_css::values::Clear::None => "none",
        mango_css::values::Clear::Left => "left",
        mango_css::values::Clear::Right => "right",
        mango_css::values::Clear::Both => "both",
        mango_css::values::Clear::InlineStart => "inline-start",
        mango_css::values::Clear::InlineEnd => "inline-end",
    };
    map.insert("clear".to_string(), clear_str.to_string());

    let z_str = match style.z_index {
        Some(z) => z.to_string(),
        None => "auto".to_string(),
    };
    map.insert("z-index".to_string(), z_str);

    let tt_str = match style.text_transform {
        mango_css::values::TextTransform::None => "none",
        mango_css::values::TextTransform::Uppercase => "uppercase",
        mango_css::values::TextTransform::Lowercase => "lowercase",
        mango_css::values::TextTransform::Capitalize => "capitalize",
    };
    map.insert("text-transform".to_string(), tt_str.to_string());
    map.insert("cursor".to_string(), style.cursor.as_str().to_string());

    // Dimensions.
    //
    // CSSOM § 2.2 requires `getComputedStyle()` to return the *used* value for
    // `width` / `height` (a resolved pixel length), not the specified value.
    // When the layout engine has produced bounds for this node we use them;
    // otherwise we fall back to the computed value.
    let used_size = state
        .try_borrow::<LayoutBounds>()
        .and_then(|b| b.borrow().get(&nid.raw()).copied());
    let (used_w, used_h) = match used_size {
        Some([_, _, w, h]) => (Some(w), Some(h)),
        _ => (None, None),
    };
    map.insert(
        "width".to_string(),
        match &style.width {
            mango_css::values::Length::Auto | mango_css::values::Length::Stretch => match used_w {
                Some(w) => format!("{w:.0}px"),
                None => {
                    format_css_length(&style.width, style.font_size, style.root_font_size, cb_w)
                }
            },
            l => format_css_length(l, style.font_size, style.root_font_size, cb_w),
        },
    );
    map.insert(
        "height".to_string(),
        match &style.height {
            mango_css::values::Length::Auto | mango_css::values::Length::Stretch => match used_h {
                Some(h) => format!("{h:.0}px"),
                None => {
                    format_css_length(&style.height, style.font_size, style.root_font_size, None)
                }
            },
            l => format_css_length(l, style.font_size, style.root_font_size, None),
        },
    );
    map.insert(
        "min-width".to_string(),
        format_css_length(
            &style.min_width,
            style.font_size,
            style.root_font_size,
            cb_w,
        ),
    );
    let max_w = match style.max_width {
        mango_css::values::Length::Auto => "none".to_string(),
        ref l => format_css_length(l, style.font_size, style.root_font_size, cb_w),
    };
    map.insert("max-width".to_string(), max_w);
    map.insert(
        "min-height".to_string(),
        format_css_length(
            &style.min_height,
            style.font_size,
            style.root_font_size,
            None,
        ),
    );
    let max_h = match style.max_height {
        mango_css::values::Length::Auto => "none".to_string(),
        ref l => format_css_length(l, style.font_size, style.root_font_size, None),
    };
    map.insert("max-height".to_string(), max_h);

    // Box sizing
    let bs_str = match style.box_sizing {
        mango_css::values::BoxSizing::BorderBox => "border-box",
        mango_css::values::BoxSizing::ContentBox => "content-box",
    };
    map.insert("box-sizing".to_string(), bs_str.to_string());

    // Margins (CSSOM § 5.1 resolved value for laid-out boxes is the used pixel value)
    let used_margins = state
        .try_borrow::<LayoutMargins>()
        .and_then(|m| m.borrow().get(&nid.raw()).copied());
    let (used_mt, used_mr, used_mb, used_ml) = match used_margins {
        Some([t, r, b, l]) => (Some(t), Some(r), Some(b), Some(l)),
        None => (None, None, None, None),
    };
    let format_margin =
        |specified: &mango_css::values::Length, used: Option<f32>, cb_w: Option<f32>| -> String {
            if let Some(u) = used {
                let rounded = (u * 1000.0).round() / 1000.0;
                if (rounded - rounded.round()).abs() < 1e-4 {
                    format!("{:.0}px", rounded.round())
                } else {
                    format!("{rounded}px")
                }
            } else {
                format_css_length(specified, style.font_size, style.root_font_size, cb_w)
            }
        };
    let mt = format_margin(&style.margin_top, used_mt, cb_w);
    let mr = format_margin(&style.margin_right, used_mr, cb_w);
    let mb = format_margin(&style.margin_bottom, used_mb, cb_w);
    let ml = format_margin(&style.margin_left, used_ml, cb_w);
    map.insert("margin-top".to_string(), mt.clone());
    map.insert("margin-right".to_string(), mr.clone());
    map.insert("margin-bottom".to_string(), mb.clone());
    map.insert("margin-left".to_string(), ml.clone());
    let margin_shorthand = serialize_4_box(&mt, &mr, &mb, &ml);
    map.insert("margin".to_string(), margin_shorthand);
    map.insert("margin-trim".to_string(), style.margin_trim().to_string());

    // Paddings
    let pt = format_padding_length(
        &style.padding_top,
        style.font_size,
        style.root_font_size,
        cb_w,
    );
    let pr = format_padding_length(
        &style.padding_right,
        style.font_size,
        style.root_font_size,
        cb_w,
    );
    let pb = format_padding_length(
        &style.padding_bottom,
        style.font_size,
        style.root_font_size,
        cb_w,
    );
    let pl = format_padding_length(
        &style.padding_left,
        style.font_size,
        style.root_font_size,
        cb_w,
    );
    map.insert("padding-top".to_string(), pt.clone());
    map.insert("padding-right".to_string(), pr.clone());
    map.insert("padding-bottom".to_string(), pb.clone());
    map.insert("padding-left".to_string(), pl.clone());
    let padding_shorthand = serialize_4_box(&pt, &pr, &pb, &pl);
    map.insert("padding".to_string(), padding_shorthand);

#[inline]
fn format_border_or_outline_width(w: f32) -> String {
    if w <= 0.0 {
        "0px".to_string()
    } else if w < 1.0 {
        "1px".to_string()
    } else {
        format!("{}px", w.floor() as u32)
    }
}

#[inline]
fn snap_as_line_width(val: f32) -> String {
    let sign = if val < 0.0 { -1.0 } else { 1.0 };
    let mag = val.abs();
    if mag == 0.0 {
        "0px".to_string()
    } else if mag < 1.0 {
        if sign < 0.0 {
            "-1px".to_string()
        } else {
            "1px".to_string()
        }
    } else {
        format!("{}px", (sign * mag.floor()) as i32)
    }
}

    // Borders
    let btw = format_border_or_outline_width(style.border_top_width);
    let brw = format_border_or_outline_width(style.border_right_width);
    let bbw = format_border_or_outline_width(style.border_bottom_width);
    let blw = format_border_or_outline_width(style.border_left_width);
    map.insert("border-top-width".to_string(), btw.clone());
    map.insert("border-right-width".to_string(), brw.clone());
    map.insert("border-bottom-width".to_string(), bbw.clone());
    map.insert("border-left-width".to_string(), blw.clone());
    map.insert("border-width".to_string(), serialize_4_box(&btw, &brw, &bbw, &blw));
    map.insert(
        "border-top-color".to_string(),
        format_css_color(&style.border_top_color),
    );
    map.insert(
        "border-right-color".to_string(),
        format_css_color(&style.border_right_color),
    );
    map.insert(
        "border-bottom-color".to_string(),
        format_css_color(&style.border_bottom_color),
    );
    map.insert(
        "border-left-color".to_string(),
        format_css_color(&style.border_left_color),
    );
    map.insert(
        "border-top-style".to_string(),
        format_border_style(style.border_top_style).to_string(),
    );
    map.insert(
        "border-right-style".to_string(),
        format_border_style(style.border_right_style).to_string(),
    );
    map.insert(
        "border-bottom-style".to_string(),
        format_border_style(style.border_bottom_style).to_string(),
    );
    map.insert(
        "border-left-style".to_string(),
        format_border_style(style.border_left_style).to_string(),
    );
    if style.border_top_color == style.border_right_color
        && style.border_right_color == style.border_bottom_color
        && style.border_bottom_color == style.border_left_color
    {
        map.insert(
            "border-color".to_string(),
            format_css_color(&style.border_top_color),
        );
    }
    if style.border_top_style == style.border_right_style
        && style.border_right_style == style.border_bottom_style
        && style.border_bottom_style == style.border_left_style
    {
        map.insert(
            "border-style".to_string(),
            format_border_style(style.border_top_style).to_string(),
        );
    }

    map.insert(
        "outline-style".to_string(),
        format_border_style(style.outline_style()).to_string(),
    );
    map.insert(
        "outline-width".to_string(),
        format_border_or_outline_width(style.outline_width()),
    );
    map.insert(
        "outline-color".to_string(),
        format_css_color(&style.outline_color()),
    );
    map.insert(
        "outline-offset".to_string(),
        snap_as_line_width(style.outline_offset()),
    );

    // Flexbox
    let fd_str = match style.flex_direction() {
        mango_css::values::FlexDirection::Row => "row",
        mango_css::values::FlexDirection::RowReverse => "row-reverse",
        mango_css::values::FlexDirection::Column => "column",
        mango_css::values::FlexDirection::ColumnReverse => "column-reverse",
    };
    map.insert("flex-direction".to_string(), fd_str.to_string());

    let fw_str = match style.flex_wrap() {
        mango_css::values::FlexWrap::NoWrap => "nowrap",
        mango_css::values::FlexWrap::Wrap => "wrap",
        mango_css::values::FlexWrap::WrapReverse => "wrap-reverse",
        mango_css::values::FlexWrap::Balance => "balance",
        mango_css::values::FlexWrap::WrapReverseBalance => "wrap-reverse balance",
    };
    map.insert("flex-wrap".to_string(), fw_str.to_string());

    let fg_str = if style.flex_grow().fract() == 0.0 {
        format!("{:.0}", style.flex_grow())
    } else {
        format!("{}", style.flex_grow())
    };
    map.insert("flex-grow".to_string(), fg_str.clone());

    let fs_str = if style.flex_shrink().fract() == 0.0 {
        format!("{:.0}", style.flex_shrink())
    } else {
        format!("{}", style.flex_shrink())
    };
    map.insert("flex-shrink".to_string(), fs_str.clone());

    let flex_basis_str = match &style.flex_basis() {
        mango_css::values::Length::Px(px) => {
            let clamped = px.max(0.0);
            let rounded = (clamped * 1000.0).round() / 1000.0;
            if (rounded - rounded.round()).abs() < 1e-4 {
                format!("{:.0}px", rounded.round())
            } else {
                format!("{rounded}px")
            }
        }
        mango_css::values::Length::Percent(pct) => {
            if pct.fract() == 0.0 {
                format!("{:.0}%", pct)
            } else {
                format!("{pct}%")
            }
        }
        mango_css::values::Length::Calc(calc) => {
            if calc.has_percent {
                format_css_length(
                    &style.flex_basis(),
                    style.font_size,
                    style.root_font_size,
                    None,
                )
            } else {
                let px = (calc.px
                    + calc.em * style.font_size
                    + calc.ex * 0.5 * style.font_size
                    + calc.rem * style.root_font_size)
                    .max(0.0);
                let rounded = (px * 1000.0).round() / 1000.0;
                if (rounded - rounded.round()).abs() < 1e-4 {
                    format!("{:.0}px", rounded.round())
                } else {
                    format!("{rounded}px")
                }
            }
        }
        mango_css::values::Length::Math(_) => {
            let px = style
                .flex_basis()
                .to_px(style.font_size, style.root_font_size, cb_w.unwrap_or(0.0))
                .max(0.0);
            let rounded = (px * 1000.0).round() / 1000.0;
            if (rounded - rounded.round()).abs() < 1e-4 {
                format!("{:.0}px", rounded.round())
            } else {
                format!("{rounded}px")
            }
        }
        _ => format_css_length(
            &style.flex_basis(),
            style.font_size,
            style.root_font_size,
            None,
        ),
    };
    map.insert("flex-basis".to_string(), flex_basis_str.clone());

    // Flex and Flex-flow shorthands
    let flex_shorthand = format!("{fg_str} {fs_str} {flex_basis_str}");
    map.insert("flex".to_string(), flex_shorthand);
    let flex_flow_shorthand = format!("{fd_str} {fw_str}");
    map.insert("flex-flow".to_string(), flex_flow_shorthand);

    let flc_str = style
        .flex_line_count()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "1".to_string());
    map.insert("flex-line-count".to_string(), flc_str);
    map.insert("order".to_string(), style.order().to_string());

    format_flex_alignment_overflow_custom(&style, cb_w, &mut map);

    for (k, v) in style.custom_properties.iter() {
        map.insert(k.clone(), v.to_css_string());
    }
    for (k, v) in &style.local_custom_properties {
        map.insert(k.clone(), v.to_css_string());
    }

    map
}
