use std::collections::HashMap;

use mango_css::values::{BoxSizing, Display, Length};
use mango_paint::{FontFamily, FontWeight};

use crate::box_tree::LayoutBox;

use super::types::{
    is_table_caption, is_table_cell, is_table_col, is_table_colgroup, is_table_row,
    is_table_row_group,
};

pub fn get_node_horizontal_spacing(node: &LayoutBox, _font_size: f32) -> f32 {
    if let Some(s) = &node.style {
        let root_fs = s.root_font_size;
        let fs = s.font_size;
        let p_l = s.padding_left.to_px(fs, root_fs, 0.0);
        let p_r = s.padding_right.to_px(fs, root_fs, 0.0);
        let b_l = s.border_left_width;
        let b_r = s.border_right_width;
        let m_l = match s.margin_left {
            Length::Px(px) => px,
            Length::Rem(rem) => rem * root_fs,
            Length::Em(em) => em * fs,
            _ => 0.0,
        };
        let m_r = match s.margin_right {
            Length::Px(px) => px,
            Length::Rem(rem) => rem * root_fs,
            Length::Em(em) => em * fs,
            _ => 0.0,
        };
        p_l + p_r + b_l + b_r + m_l + m_r
    } else {
        node.dimensions.padding.left
            + node.dimensions.padding.right
            + node.dimensions.border.left
            + node.dimensions.border.right
            + node.dimensions.margin.left
            + node.dimensions.margin.right
    }
}

/// Measures the intrinsic min-content and max-content width of a node.
/// Recognizes nested tables and computes their min/max content recursively.
pub fn measure_box_intrinsic_widths<S: std::hash::BuildHasher>(
    node: &LayoutBox,
    default_font_size: f32,
    default_weight: FontWeight,
    default_family: FontFamily,
    memo: &mut HashMap<usize, (f32, f32), S>,
) -> (f32, f32) {
    measure_box_intrinsic_widths_internal(
        node,
        default_font_size,
        default_weight,
        default_family,
        memo,
        None,
        false,
    )
}

/// Measures the intrinsic min-content and max-content width of a node based purely
/// on its contents, ignoring any explicit specified width on the node itself.
pub fn measure_box_content_intrinsic_widths<S: std::hash::BuildHasher>(
    node: &LayoutBox,
    default_font_size: f32,
    default_weight: FontWeight,
    default_family: FontFamily,
    memo: &mut HashMap<usize, (f32, f32), S>,
) -> (f32, f32) {
    measure_box_content_intrinsic_widths_with_height(
        node,
        default_font_size,
        default_weight,
        default_family,
        memo,
        None,
    )
}

/// Measures content intrinsic width while supplying a definite containing block height
/// for aspect-ratio and percentage-height child resolution.
pub fn measure_box_content_intrinsic_widths_with_height<S: std::hash::BuildHasher>(
    node: &LayoutBox,
    default_font_size: f32,
    default_weight: FontWeight,
    default_family: FontFamily,
    memo: &mut HashMap<usize, (f32, f32), S>,
    containing_height: Option<f32>,
) -> (f32, f32) {
    measure_box_intrinsic_widths_internal(
        node,
        default_font_size,
        default_weight,
        default_family,
        memo,
        containing_height,
        true,
    )
}

pub fn measure_box_intrinsic_widths_with_height<S: std::hash::BuildHasher>(
    node: &LayoutBox,
    default_font_size: f32,
    default_weight: FontWeight,
    default_family: FontFamily,
    memo: &mut HashMap<usize, (f32, f32), S>,
    containing_height: Option<f32>,
) -> (f32, f32) {
    measure_box_intrinsic_widths_internal(
        node,
        default_font_size,
        default_weight,
        default_family,
        memo,
        containing_height,
        false,
    )
}

fn measure_box_intrinsic_widths_internal<S: std::hash::BuildHasher>(
    node: &LayoutBox,
    default_font_size: f32,
    default_weight: FontWeight,
    default_family: FontFamily,
    memo: &mut HashMap<usize, (f32, f32), S>,
    containing_height: Option<f32>,
    ignore_own_explicit_width: bool,
) -> (f32, f32) {
    crate::scratchpad::with_intrinsic_measuring(|| {
        measure_box_intrinsic_widths_body(
            node,
            default_font_size,
            default_weight,
            default_family,
            memo,
            containing_height,
            ignore_own_explicit_width,
        )
    })
}

fn measure_box_intrinsic_widths_body<S: std::hash::BuildHasher>(
    node: &LayoutBox,
    default_font_size: f32,
    default_weight: FontWeight,
    default_family: FontFamily,
    memo: &mut HashMap<usize, (f32, f32), S>,
    containing_height: Option<f32>,
    ignore_own_explicit_width: bool,
) -> (f32, f32) {
    // A percentage-height flex subtree has different intrinsic width when its
    // containing block height changes only if aspect-ratio or replaced sizing is present.
    let node_key = (node.box_id as usize)
        ^ (if ignore_own_explicit_width {
            0x5555_5555
        } else {
            0
        });
    let height_key = containing_height.map(f32::to_bits).unwrap_or(0);
    let key = node_key.rotate_left(17) ^ height_key as usize;
    if let Some(&res) = memo.get(&key) {
        return res;
    }

    if node.style.as_ref().is_some_and(|style| {
        style.display == Display::None
            || matches!(
                style.position,
                mango_css::values::Position::Absolute | mango_css::values::Position::Fixed
            )
    }) {
        let res = (0.0, 0.0);
        memo.insert(key, res);
        return res;
    }

    let font_size = node
        .style
        .as_ref()
        .map(|s| s.font_size)
        .unwrap_or(default_font_size);
    let is_bold = node
        .style
        .as_ref()
        .map(|s| crate::inline_flow::is_bold_weight(s.font_weight, s.font_size))
        .unwrap_or(false);
    let weight = if is_bold {
        FontWeight::Bold
    } else {
        default_weight
    };
    let family = node
        .style
        .as_ref()
        .map(|s| mango_text::resolve_family(&s.font_family))
        .unwrap_or(default_family);

    // 1. Text node measurement
    if let Some(text) = node.text() {
        let is_vertical = node
            .style
            .as_ref()
            .map(|s| s.writing_mode.is_vertical())
            .unwrap_or(false);
        if is_vertical {
            let line_h = node
                .style
                .as_ref()
                .and_then(|s| s.line_height)
                .unwrap_or(font_size * 1.2);
            let res = (line_h, line_h);
            memo.insert(key, res);
            return res;
        }
        let preserves_spaces = node.style.as_ref().is_some_and(|s| {
            matches!(
                s.white_space,
                mango_css::values::WhiteSpace::Pre
                    | mango_css::values::WhiteSpace::PreWrap
                    | mango_css::values::WhiteSpace::BreakSpaces
            )
        });
        let is_nowrap = node.style.as_ref().is_some_and(|s| {
            matches!(
                s.white_space,
                mango_css::values::WhiteSpace::Nowrap | mango_css::values::WhiteSpace::Pre
            )
        });
        let letter_spacing = node
            .style
            .as_ref()
            .map(|s| s.letter_spacing().to_px(s.font_size, s.root_font_size, 0.0))
            .unwrap_or(0.0);
        let mut max_word_w = 0.0f32;
        let mut max_line_w = 0.0f32;

        for raw_line in text.split('\n') {
            let line = if preserves_spaces {
                raw_line
            } else {
                raw_line.trim_matches(|c: char| c.is_ascii_whitespace())
            };
            let line_w = crate::inline_flow::measure_text_width_with_style_and_spacing(
                line,
                font_size,
                weight,
                family,
                letter_spacing,
            );
            if line_w > max_line_w {
                max_line_w = line_w;
            }
            if !is_nowrap {
                for word in line.split(|c: char| c.is_ascii_whitespace()) {
                    if word.is_empty() {
                        continue;
                    }
                    let word_w = crate::inline_flow::measure_text_width_with_style_and_spacing(
                        word,
                        font_size,
                        weight,
                        family,
                        letter_spacing,
                    );
                    if word_w > max_word_w {
                        max_word_w = word_w;
                    }
                }
            }
        }
        let min_w = if is_nowrap { max_line_w } else { max_word_w };
        let res = (min_w, max_line_w);
        memo.insert(key, res);
        return res;
    }

    let has_explicit_px_width = !ignore_own_explicit_width
        && matches!(node.style.as_ref().map(|s| s.width), Some(Length::Px(px)) if px >= 0.0);
    if !has_explicit_px_width
        && let Some(contained_iw) = crate::containment::resolve_contained_intrinsic_width(
            node,
            0.0,
            containing_height.unwrap_or(0.0),
        )
        && (contained_iw.is_some() || !crate::containment::is_single_select(node))
    {
        let mut cw_min = contained_iw.unwrap_or(0.0);
        let mut cw_max = cw_min;
        super::balance::apply_min_max_width_bounds(node, font_size, &mut cw_min, &mut cw_max);
        let spacing = get_node_horizontal_spacing(node, font_size);
        let res = (cw_min + spacing, cw_max + spacing);
        memo.insert(key, res);
        return res;
    }

    // 2. Form controls & Replaced elements
    if node.tag_name.as_deref() == Some("select") {
        let mut w = None;
        if let Some(style) = &node.style {
            match style.width {
                Length::Px(px) if px > 0.0 => w = Some(px),
                _ => {}
            }
        }
        let fixed_w = w.unwrap_or_else(|| {
            let text = node
                .get_attribute("_mango_selected_text")
                .or_else(|| node.get_attribute("value"))
                .unwrap_or("Select...");
            let pad_h = if let Some(s) = node.style.as_ref() {
                s.padding_left.to_px(s.font_size, s.root_font_size, 0.0)
                    + s.padding_right.to_px(s.font_size, s.root_font_size, 0.0)
                    + s.border_left_width
                    + s.border_right_width
            } else {
                node.dimensions.padding.horizontal() + node.dimensions.border.horizontal()
            };
            let text_w =
                crate::inline_flow::measure_text_width_with_style(text, font_size, weight, family);
            let arrow_space = if node
                .style
                .as_ref()
                .map(|s| s.appearance == mango_css::values::Appearance::None)
                .unwrap_or(false)
            {
                20.0
            } else {
                28.0
            };
            (text_w + pad_h + arrow_space).max(60.0)
        });
        let res = (fixed_w, fixed_w);
        memo.insert(key, res);
        return res;
    }

    if node.tag_name.as_deref() == Some("input") {
        let mut w = None;
        if let Some(w_attr) = node.get_attribute("width") {
            let trimmed = w_attr.trim().trim_end_matches("px");
            if let Ok(val) = trimmed.parse::<f32>()
                && val > 0.0
            {
                w = Some(val);
            }
        }
        if !ignore_own_explicit_width
            && w.is_none()
            && let Some(style) = &node.style
        {
            match style.width {
                Length::Px(px) if px > 0.0 => w = Some(px),
                _ => {}
            }
        }
        let fixed_w = w.unwrap_or_else(|| {
            let itype = node.get_attribute("type").unwrap_or("text");
            if itype == "checkbox" || itype == "radio" {
                return 16.0;
            }
            let pad_h = if let Some(s) = node.style.as_ref() {
                s.padding_left.to_px(s.font_size, s.root_font_size, 0.0)
                    + s.padding_right.to_px(s.font_size, s.root_font_size, 0.0)
                    + s.border_left_width
                    + s.border_right_width
            } else {
                node.dimensions.padding.horizontal() + node.dimensions.border.horizontal()
            };
            if itype == "submit" || itype == "button" || itype == "reset" {
                let val = node.get_attribute("value").unwrap_or("Submit");
                let text_w = crate::inline_flow::measure_text_width_with_style(
                    val, font_size, weight, family,
                );
                return (text_w + pad_h + 16.0).max(40.0);
            }
            let size = node
                .get_attribute("size")
                .and_then(|s| s.trim().parse::<f32>().ok())
                .unwrap_or(20.0);
            (size * (font_size * 0.55) + 8.0).max(60.0)
        });
        let res = (fixed_w, fixed_w);
        memo.insert(key, res);
        return res;
    }

    if node.tag_name.as_deref() == Some("button")
        && !matches!(
            node.style.as_ref().map(|s| s.display),
            Some(Display::Flex)
                | Some(Display::InlineFlex)
                | Some(Display::Grid)
                | Some(Display::InlineGrid)
        )
    {
        let mut w = None;
        if let Some(style) = &node.style {
            match style.width {
                Length::Px(px) if px > 0.0 => w = Some(px),
                _ => {}
            }
        }
        if let Some(fixed_w) = w {
            let res = (fixed_w, fixed_w);
            memo.insert(key, res);
            return res;
        }
        // If button has children (text/elements), measure child content
        let mut sum_min = 0.0f32;
        let mut sum_max = 0.0f32;
        for child in &node.children {
            let (c_min, c_max) =
                measure_box_intrinsic_widths(child, font_size, weight, family, memo);
            sum_min += c_min;
            sum_max += c_max;
        }
        let pad_h = get_node_horizontal_spacing(node, font_size);
        let default_pad = if node.style.as_ref().is_none_or(|s| {
            s.padding_left == Length::Auto || matches!(s.padding_left, Length::Px(px) if px == 0.0)
        }) {
            12.0
        } else {
            0.0
        };
        let btn_min = (sum_min + pad_h + default_pad).max(32.0);
        let btn_max = (sum_max + pad_h + default_pad).max(32.0);
        let is_nowrap = node.style.as_ref().is_some_and(|s| {
            matches!(
                s.white_space,
                mango_css::values::WhiteSpace::Nowrap | mango_css::values::WhiteSpace::Pre
            )
        });
        let btn_min = if is_nowrap {
            btn_min.max(btn_max)
        } else {
            btn_min
        };
        let res = (btn_min, btn_max);
        memo.insert(key, res);
        return res;
    }

    if matches!(
        node.tag_name.as_deref(),
        Some("img") | Some("svg") | Some("iframe") | Some("canvas") | Some("video")
    ) || node.box_type.is_replaced()
    {
        let mut w = None;
        // Replaced elements with `width: auto` and a resolved height + intrinsic aspect ratio
        // compute their transferred inline size from `height * ratio` (e.g. `<canvas height="100%">`).
        if let Some(style) = &node.style
            && style.width == Length::Auto
            && style.height != Length::Auto
        {
            let ratio =
                style
                    .aspect_ratio()
                    .filter(|&r| r > 0.0)
                    .or_else(|| match &node.box_type {
                        crate::box_model::BoxType::ReplacedElement {
                            intrinsic_width,
                            intrinsic_height,
                            ..
                        }
                        | crate::box_model::BoxType::Canvas {
                            intrinsic_width,
                            intrinsic_height,
                            ..
                        }
                        | crate::box_model::BoxType::IFrame {
                            intrinsic_width,
                            intrinsic_height,
                            ..
                        }
                        | crate::box_model::BoxType::Video {
                            intrinsic_width,
                            intrinsic_height,
                            ..
                        }
                        | crate::box_model::BoxType::Audio {
                            intrinsic_width,
                            intrinsic_height,
                            ..
                        } if *intrinsic_width > 0.0 && *intrinsic_height > 0.0 => {
                            Some(*intrinsic_width / *intrinsic_height)
                        }
                        _ => None,
                    });
            if let Some(r) = ratio {
                let base_h = containing_height
                    .filter(|&h| h > 0.0)
                    .unwrap_or(node.dimensions.content.size.height);
                let resolved_h = match style.height {
                    Length::Px(px) if px > 0.0 => Some(px),
                    Length::Percent(p) if base_h > 0.0 => Some((p / 100.0) * base_h),
                    _ => None,
                };
                if let Some(h_px) = resolved_h {
                    w = Some(h_px * r);
                }
            }
        }
        if w.is_none()
            && let Some(w_attr) = node.get_attribute("width")
        {
            let trimmed = w_attr.trim().trim_end_matches("px");
            if let Ok(val) = trimmed.parse::<f32>()
                && val > 0.0
            {
                w = Some(val);
            }
        }
        if !ignore_own_explicit_width
            && w.is_none()
            && let Some(style) = &node.style
        {
            match style.width {
                Length::Px(px) if px > 0.0 => w = Some(px),
                _ => {}
            }
        }
        let fixed_w = w.unwrap_or(if node.dimensions.content.width() > 0.0 {
            node.dimensions.content.width()
        } else {
            match &node.box_type {
                crate::box_model::BoxType::ReplacedElement {
                    intrinsic_width, ..
                }
                | crate::box_model::BoxType::IFrame {
                    intrinsic_width, ..
                } if *intrinsic_width > 0.0 => *intrinsic_width,
                _ => 16.0,
            }
        });
        // Intrinsic replaced sizes still participate in the CSS min/max
        // constraints. In particular, an SVG or image with `max-width`
        // must not force a flex item's automatic minimum to its uncapped
        // natural bitmap width.
        let mut min_content_w = fixed_w;
        let mut max_content_w = fixed_w;
        super::balance::apply_min_max_width_bounds(
            node,
            font_size,
            &mut min_content_w,
            &mut max_content_w,
        );

        let is_border_box = node
            .style
            .as_ref()
            .map(|s| s.box_sizing == BoxSizing::BorderBox)
            .unwrap_or(false);
        let spacing = get_node_horizontal_spacing(node, font_size);
        let total_w = if is_border_box {
            let m_h = if let Some(s) = &node.style {
                let fs = s.font_size;
                let rfs = s.root_font_size;
                let ml = s.margin_left.to_px(fs, rfs, 0.0);
                let mr = s.margin_right.to_px(fs, rfs, 0.0);
                ml + mr
            } else {
                node.dimensions.margin.left + node.dimensions.margin.right
            };
            min_content_w + m_h
        } else {
            min_content_w + spacing
        };
        let total_max_w = if is_border_box {
            max_content_w
                + if let Some(s) = &node.style {
                    s.margin_left.to_px(s.font_size, s.root_font_size, 0.0)
                        + s.margin_right.to_px(s.font_size, s.root_font_size, 0.0)
                } else {
                    node.dimensions.margin.left + node.dimensions.margin.right
                }
        } else {
            max_content_w + spacing
        };
        let res = (total_w, total_max_w.max(total_w));
        memo.insert(key, res);
        return res;
    }

    // 2. Check explicit width on containers before layout-specific measurements
    if !ignore_own_explicit_width && let Some(style) = &node.style {
        match style.width {
            Length::Px(px) if px >= 0.0 => {
                let non_content_h = get_node_horizontal_spacing(node, font_size);
                let w = if style.box_sizing == BoxSizing::BorderBox {
                    (px - non_content_h).max(0.0)
                } else {
                    px
                };
                let res = (w + non_content_h, w + non_content_h);
                memo.insert(key, res);
                return res;
            }
            _ => {}
        }
        if let Some(ratio) = style.aspect_ratio().filter(|&r| r > 0.0) {
            let base_h = containing_height
                .filter(|&h| h > 0.0)
                .unwrap_or(node.dimensions.content.size.height);
            let h = match style.height {
                Length::Px(px) if px > 0.0 => Some(px),
                Length::Percent(p) if base_h > 0.0 => Some((p / 100.0) * base_h),
                _ => None,
            };
            if let Some(h_val) = h {
                let non_content_h = get_node_horizontal_spacing(node, font_size);
                let w = h_val * ratio;
                let res = (w + non_content_h, w + non_content_h);
                memo.insert(key, res);
                return res;
            }
        }
    }

    // Flex container intrinsic measurement
    if matches!(
        node.style.as_ref().map(|s| s.display),
        Some(Display::Flex) | Some(Display::InlineFlex)
    ) {
        let res = super::intrinsic_flex::measure_flex_container_intrinsic_widths(
            node,
            font_size,
            weight,
            family,
            memo,
            containing_height,
        );
        memo.insert(key, res);
        return res;
    }

    // Grid container intrinsic measurement
    if matches!(
        node.style.as_ref().map(|s| s.display),
        Some(Display::Grid | Display::InlineGrid | Display::GridLanes | Display::InlineGridLanes,)
    ) {
        let (mut grid_min_w, mut grid_max_w) =
            crate::grid_flow::measure_grid_intrinsic_widths(node, font_size);
        super::balance::apply_min_max_width_bounds(
            node,
            font_size,
            &mut grid_min_w,
            &mut grid_max_w,
        );
        let non_content_h = get_node_horizontal_spacing(node, font_size);
        let res = (grid_min_w + non_content_h, grid_max_w + non_content_h);
        memo.insert(key, res);
        return res;
    }

    // 3. Table intrinsic measurement (CSS 2.1 § 17.5.2 & CSS Tables 3 § 3)
    if node.tag_name.as_deref() == Some("table")
        || matches!(
            node.style.as_ref().map(|s| s.display),
            Some(Display::Table | Display::InlineTable)
        )
    {
        let mut caption_min_w = 0.0f32;
        let mut caption_max_w = 0.0f32;

        for child in &node.children {
            if is_table_caption(child) {
                let (c_min, c_max) = measure_box_intrinsic_widths(
                    child,
                    default_font_size,
                    default_weight,
                    default_family,
                    memo,
                );
                let h_spacing = get_node_horizontal_spacing(child, font_size);
                caption_min_w = caption_min_w.max(c_min + h_spacing);
                caption_max_w = caption_max_w.max(c_max + h_spacing);
            }
        }

        let col_specs = super::standalone::extract_colgroup_specs(node, 10000.0);
        let mut n_cols_min: Vec<f32> = Vec::new();
        let mut n_cols_max: Vec<f32> = Vec::new();
        for (i, spec) in col_specs.iter().enumerate() {
            if let Some(w) = spec {
                while n_cols_min.len() <= i {
                    n_cols_min.push(0.0);
                    n_cols_max.push(0.0);
                }
                n_cols_min[i] = n_cols_min[i].max(*w);
                n_cols_max[i] = n_cols_max[i].max(*w);
            }
        }

        let mut multi_col_cells: Vec<(usize, usize, f32, f32)> = Vec::new();

        let mut visit_row_cells = |cells: &[&LayoutBox]| {
            let mut c_idx = 0;
            for cell in cells {
                let span = cell
                    .get_attribute("colspan")
                    .and_then(|s| s.trim().parse::<usize>().ok())
                    .unwrap_or(1)
                    .max(1);
                while n_cols_min.len() < c_idx + span {
                    n_cols_min.push(0.0);
                    n_cols_max.push(0.0);
                }
                let (c_min, mut c_max) = measure_box_intrinsic_widths(
                    cell,
                    default_font_size,
                    default_weight,
                    default_family,
                    memo,
                );
                if let Some(w_attr) = cell.get_attribute("width") {
                    let w_str = w_attr.trim();
                    if !w_str.ends_with('%') {
                        let num_str = w_str.strip_suffix("px").unwrap_or(w_str).trim();
                        if let Ok(px) = num_str.parse::<f32>()
                            && px > 0.0
                        {
                            c_max = c_max.max(px);
                        }
                    }
                }
                if let Some(s) = &cell.style {
                    match s.width {
                        Length::Px(px) if px > 0.0 => c_max = c_max.max(px),
                        _ => {}
                    }
                }

                if span == 1 {
                    n_cols_min[c_idx] = n_cols_min[c_idx].max(c_min);
                    n_cols_max[c_idx] = n_cols_max[c_idx].max(c_max);
                } else {
                    multi_col_cells.push((c_idx, span, c_min, c_max));
                }
                c_idx += span;
            }
        };

        let mut current_implicit_row: Vec<&LayoutBox> = Vec::new();

        for child in &node.children {
            if is_table_caption(child) || is_table_col(child) || is_table_colgroup(child) {
                if !current_implicit_row.is_empty() {
                    visit_row_cells(&current_implicit_row);
                    current_implicit_row.clear();
                }
                continue;
            }
            if is_table_row_group(child) {
                if !current_implicit_row.is_empty() {
                    visit_row_cells(&current_implicit_row);
                    current_implicit_row.clear();
                }
                let mut group_implicit_row: Vec<&LayoutBox> = Vec::new();
                for r in &child.children {
                    if is_table_row(r) {
                        if !group_implicit_row.is_empty() {
                            visit_row_cells(&group_implicit_row);
                            group_implicit_row.clear();
                        }
                        let row_cells: Vec<&LayoutBox> = r.children.iter().collect();
                        visit_row_cells(&row_cells);
                    } else if is_table_cell(r) {
                        group_implicit_row.push(r);
                    } else if !is_table_caption(r) && !is_table_col(r) && !is_table_colgroup(r) {
                        group_implicit_row.push(r);
                    }
                }
                if !group_implicit_row.is_empty() {
                    visit_row_cells(&group_implicit_row);
                }
            } else if is_table_row(child) {
                if !current_implicit_row.is_empty() {
                    visit_row_cells(&current_implicit_row);
                    current_implicit_row.clear();
                }
                let row_cells: Vec<&LayoutBox> = child.children.iter().collect();
                visit_row_cells(&row_cells);
            } else if is_table_cell(child) {
                current_implicit_row.push(child);
            } else {
                current_implicit_row.push(child);
            }
        }
        if !current_implicit_row.is_empty() {
            visit_row_cells(&current_implicit_row);
        }

        for (c_idx, span, c_min, c_max) in multi_col_cells {
            let current_span_min: f32 = (0..span).map(|k| n_cols_min[c_idx + k]).sum();
            if c_min > current_span_min {
                let extra = (c_min - current_span_min) / span as f32;
                for k in 0..span {
                    n_cols_min[c_idx + k] += extra;
                }
            }
            let current_span_max: f32 = (0..span).map(|k| n_cols_max[c_idx + k]).sum();
            if c_max > current_span_max {
                let extra = (c_max - current_span_max) / span as f32;
                for k in 0..span {
                    n_cols_max[c_idx + k] += extra;
                }
            }
        }

        let is_collapse = node
            .style
            .as_ref()
            .map(|s| s.border_collapse() == mango_css::values::BorderCollapse::Collapse)
            .unwrap_or(false);
        let border_spacing = if is_collapse {
            0.0
        } else if let Some(cs) = node
            .get_attribute("cellspacing")
            .and_then(|s| s.trim().parse::<f32>().ok())
        {
            cs
        } else if let Some(s) = &node.style {
            s.border_spacing()
        } else {
            0.0
        };

        let num_cols = n_cols_min.len();
        let total_spacing = if is_collapse || num_cols == 0 {
            0.0
        } else {
            (num_cols + 1) as f32 * border_spacing
        };

        let grid_min = if num_cols > 0 {
            n_cols_min.iter().sum::<f32>() + total_spacing
        } else {
            0.0
        };
        let grid_max = if num_cols > 0 {
            n_cols_max.iter().sum::<f32>() + total_spacing
        } else {
            0.0
        };

        let total_content_min = grid_min.max(caption_min_w);
        let total_content_max = grid_max.max(caption_max_w);

        let non_content_h = get_node_horizontal_spacing(node, font_size);

        let mut table_min = total_content_min + non_content_h;
        let mut table_max = total_content_max + non_content_h;

        if !ignore_own_explicit_width {
            let mut explicit_table_w = None;
            if let Some(w_attr) = node.get_attribute("width") {
                let trimmed = w_attr.trim().trim_end_matches("px");
                if let Ok(val) = trimmed.parse::<f32>()
                    && val > 0.0
                {
                    explicit_table_w = Some(val);
                }
            }
            if explicit_table_w.is_none()
                && let Some(style) = &node.style
            {
                match style.width {
                    Length::Px(px) if px > 0.0 => explicit_table_w = Some(px),
                    _ => {}
                }
            }
            if let Some(ew) = explicit_table_w {
                table_max = table_max.max(ew + non_content_h);
            }

            if let Some(style) = &node.style {
                if let Length::Px(min_w) = style.min_width {
                    table_min = table_min.max(min_w);
                    table_max = table_max.max(min_w);
                }
                if let Length::Px(max_w) = style.max_width {
                    table_max = table_max.min(max_w).max(table_min);
                }
            }
        }

        let res = (table_min.max(0.0), table_max.max(table_min));
        memo.insert(key, res);
        return res;
    }

    // 4. General container: check explicit width first, otherwise max of child intrinsic widths
    if !ignore_own_explicit_width && let Some(style) = &node.style {
        match style.width {
            Length::Px(px) if px >= 0.0 => {
                let non_content_h = get_node_horizontal_spacing(node, font_size);
                let w = if style.box_sizing == BoxSizing::BorderBox {
                    (px - non_content_h).max(0.0)
                } else {
                    px
                };
                let res = (w + non_content_h, w + non_content_h);
                memo.insert(key, res);
                return res;
            }
            _ => {}
        }
    }

    let mut min_w = 0.0f32;
    let mut max_w = 0.0f32;
    let mut current_line_max = 0.0f32;
    for child in &node.children {
        if child.tag_name.as_deref() == Some("br") {
            max_w = max_w.max(current_line_max);
            current_line_max = 0.0;
            continue;
        }
        if child.style.as_ref().is_some_and(|child_style| {
            child_style.display == Display::None
                || matches!(
                    child_style.position,
                    mango_css::values::Position::Absolute | mango_css::values::Position::Fixed
                )
        }) {
            continue;
        }
        let (c_min, c_max) = measure_box_intrinsic_widths_with_height(
            child,
            font_size,
            weight,
            family,
            memo,
            Some(child_style_height(node, containing_height)),
        );
        min_w = min_w.max(c_min);

        let is_child_inline = child.is_inline()
            || child
                .style
                .as_ref()
                .map(|s| {
                    s.float != mango_css::values::Float::None
                        || matches!(
                            s.display,
                            Display::Inline
                                | Display::InlineBlock
                                | Display::InlineFlex
                                | Display::InlineGrid
                                | Display::InlineGridLanes
                        )
                })
                .unwrap_or(false);

        if is_child_inline {
            current_line_max += c_max;
        } else {
            max_w = max_w.max(current_line_max);
            current_line_max = 0.0;
            max_w = max_w.max(c_max);
        }
    }
    max_w = max_w.max(current_line_max);
    if node
        .style
        .as_ref()
        .is_some_and(|s| s.overflow_y == mango_css::values::Overflow::Scroll)
    {
        min_w += 6.0;
        max_w += 6.0;
    }
    let is_nowrap = node.style.as_ref().is_some_and(|s| {
        matches!(
            s.white_space,
            mango_css::values::WhiteSpace::Nowrap | mango_css::values::WhiteSpace::Pre
        )
    });
    let is_vertical = node
        .style
        .as_ref()
        .map(|s| s.writing_mode.is_vertical())
        .unwrap_or(false);
    if is_nowrap || is_vertical {
        min_w = min_w.max(max_w);
    }
    if let Some(style) = &node.style {
        if !style.writing_mode.is_vertical()
            && (style.column_count().is_some() || style.column_width().is_some())
        {
            let count = style.column_count().unwrap_or(1).max(1) as f32;
            let col_w = style
                .column_width()
                .map(|l| {
                    l.to_px_with_viewport(style.font_size, style.root_font_size, 0.0, 0.0)
                        .max(min_w)
                })
                .unwrap_or(max_w);
            let gap = style
                .column_gap()
                .to_px_with_viewport(style.font_size, style.root_font_size, 0.0, 0.0)
                .max(0.0);
            let multi_max = (count * col_w + (count - 1.0) * gap).max(min_w);
            max_w = max_w.max(multi_max);
        }
        if !ignore_own_explicit_width {
            match style.width {
                Length::MinContent => max_w = min_w,
                Length::MaxContent | Length::Content => min_w = max_w,
                _ => {}
            }
        }
        super::balance::apply_min_max_width_bounds(node, font_size, &mut min_w, &mut max_w);
    }
    let non_content_h = get_node_horizontal_spacing(node, font_size);
    let res = (min_w + non_content_h, max_w + non_content_h);
    memo.insert(key, res);
    res
}

pub(crate) fn child_style_height(node: &LayoutBox, containing_height: Option<f32>) -> f32 {
    let Some(style) = node.style.as_ref() else {
        return node.dimensions.content.size.height.max(0.0);
    };
    let base = containing_height
        .filter(|height| *height > 0.0)
        .unwrap_or(node.dimensions.content.size.height);
    let resolved =
        style
            .height
            .to_px_with_viewport(style.font_size, style.root_font_size, base, base);
    if resolved > 0.0 { resolved } else { base }
}

pub use super::cells::cell_intrinsic_metrics;
