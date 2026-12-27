use mango_css::values::{
    Direction, Display, FlexDirection, FlexWrap, Length, Position, WritingMode,
};

use crate::box_tree::LayoutBox;

/// Applies CSS Box Model Level 4 `margin-trim` rules to container children.
pub fn apply_margin_trim(root_box: &mut LayoutBox) {
    let trim_str = match &root_box.style {
        Some(s) if !s.margin_trim().is_empty() && s.margin_trim() != "none" => s.margin_trim(),
        _ => return,
    };

    let tokens: Vec<&str> = trim_str.split_whitespace().collect();
    let trim_block_start = tokens.iter().any(|&t| t == "block" || t == "block-start");
    let trim_block_end = tokens.iter().any(|&t| t == "block" || t == "block-end");
    let trim_inline_start = tokens.iter().any(|&t| t == "inline" || t == "inline-start");
    let trim_inline_end = tokens.iter().any(|&t| t == "inline" || t == "inline-end");

    if !trim_block_start && !trim_block_end && !trim_inline_start && !trim_inline_end {
        return;
    }

    let wm = root_box
        .style
        .as_ref()
        .map(|s| s.writing_mode)
        .unwrap_or(WritingMode::HorizontalTb);
    let dir = root_box
        .style
        .as_ref()
        .map(|s| s.direction)
        .unwrap_or(Direction::Ltr);

    let in_flow_indices: Vec<usize> = root_box
        .children
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let pos = c
                .style
                .as_ref()
                .map(|s| s.position)
                .unwrap_or(Position::Static);
            if matches!(pos, Position::Absolute | Position::Fixed) {
                None
            } else {
                Some(i)
            }
        })
        .collect();

    if in_flow_indices.is_empty() {
        return;
    }

    let display = root_box
        .style
        .as_ref()
        .map(|s| s.display)
        .unwrap_or(Display::Block);
    let is_flex = display == Display::Flex || display == Display::InlineFlex;
    let is_grid = matches!(
        display,
        Display::Grid | Display::InlineGrid | Display::GridLanes | Display::InlineGridLanes
    );

    if is_flex {
        trim_flex_margins(
            root_box,
            &in_flow_indices,
            trim_block_start,
            trim_block_end,
            trim_inline_start,
            trim_inline_end,
            wm,
            dir,
        );
    } else if is_grid {
        trim_grid_margins(
            root_box,
            &in_flow_indices,
            trim_block_start,
            trim_block_end,
            trim_inline_start,
            trim_inline_end,
            wm,
            dir,
        );
    } else {
        trim_block_container_margins(
            root_box,
            &in_flow_indices,
            trim_block_start,
            trim_block_end,
            trim_inline_start,
            trim_inline_end,
            wm,
            dir,
        );
    }
}

fn trim_block_container_margins(
    root_box: &mut LayoutBox,
    in_flow_indices: &[usize],
    trim_block_start: bool,
    trim_block_end: bool,
    trim_inline_start: bool,
    trim_inline_end: bool,
    wm: WritingMode,
    dir: Direction,
) {
    if trim_block_start {
        for &idx in in_flow_indices {
            let child = &mut root_box.children[idx];
            recursively_trim_block_start(child, wm, dir);
            if !is_self_collapsing(child, wm) {
                break;
            }
        }
    }

    if trim_block_end {
        for &idx in in_flow_indices.iter().rev() {
            let child = &mut root_box.children[idx];
            recursively_trim_block_end(child, wm, dir);
            if !is_self_collapsing(child, wm) {
                break;
            }
        }
    }

    if trim_inline_start {
        for &idx in in_flow_indices {
            zero_container_inline_start(&mut root_box.children[idx], wm, dir);
        }
    }

    if trim_inline_end {
        for &idx in in_flow_indices {
            zero_container_inline_end(&mut root_box.children[idx], wm, dir);
        }
    }
}

fn estimate_natural_block_size(b: &LayoutBox, wm: WritingMode) -> f32 {
    if b.is_inline() {
        return 0.0;
    }
    let pos = b
        .style
        .as_ref()
        .map(|s| s.position)
        .unwrap_or(Position::Static);
    if matches!(pos, Position::Absolute | Position::Fixed) {
        return 0.0;
    }
    let (pad_b, border_b, explicit_b, min_b, max_b) = match &b.style {
        Some(s) => {
            let fs = s.font_size;
            let rfs = s.root_font_size;
            let to_px = |l: &Length| -> Option<f32> {
                match l {
                    Length::Auto => None,
                    _ => Some(l.to_px_with_viewport(fs, rfs, 0.0, 0.0).max(0.0)),
                }
            };
            if wm.is_vertical() {
                (
                    s.padding_left.to_px(fs, rfs, 0.0) + s.padding_right.to_px(fs, rfs, 0.0),
                    s.border_left_width + s.border_right_width,
                    to_px(&s.width),
                    to_px(&s.min_width),
                    to_px(&s.max_width),
                )
            } else {
                (
                    s.padding_top.to_px(fs, rfs, 0.0) + s.padding_bottom.to_px(fs, rfs, 0.0),
                    s.border_top_width + s.border_bottom_width,
                    to_px(&s.height),
                    to_px(&s.min_height),
                    to_px(&s.max_height),
                )
            }
        }
        None => (0.0, 0.0, None, None, None),
    };
    let mut content_h = if let Some(h) = explicit_b {
        h
    } else {
        let mut total = 0.0f32;
        for c in &b.children {
            total += estimate_natural_block_size(c, wm);
        }
        total
    };
    if let Some(mx) = max_b {
        content_h = content_h.min(mx);
    }
    if let Some(mn) = min_b {
        content_h = content_h.max(mn);
    }
    content_h + pad_b + border_b
}

fn recursively_trim_block_start(child: &mut LayoutBox, wm: WritingMode, dir: Direction) {
    zero_container_block_start(child, wm, dir);
    if is_self_collapsing(child, wm) {
        zero_container_block_end(child, wm, dir);
    }
    let has_strut = if let Some(s) = &child.style {
        if wm.is_vertical() {
            s.border_left_width > 0.0
                || s.padding_left != Length::Px(0.0)
                || crate::block_flow::bfc::establishes_bfc(child)
        } else {
            s.border_top_width > 0.0
                || s.padding_top != Length::Px(0.0)
                || crate::block_flow::bfc::establishes_bfc(child)
        }
    } else {
        false
    };
    if !has_strut {
        for c in &mut child.children {
            if c.is_out_of_flow() {
                continue;
            }
            recursively_trim_block_start(c, wm, dir);
            if !is_self_collapsing(c, wm) {
                break;
            }
        }
    }
}

fn recursively_trim_block_end(child: &mut LayoutBox, wm: WritingMode, dir: Direction) {
    zero_container_block_end(child, wm, dir);
    if is_self_collapsing(child, wm) {
        zero_container_block_start(child, wm, dir);
    }
    let has_strut = if let Some(s) = &child.style {
        let fs = s.font_size;
        let rfs = s.root_font_size;
        let (has_edge_strut, block_len, min_len, max_len) = if wm.is_vertical() {
            (
                s.border_right_width > 0.0 || s.padding_right != Length::Px(0.0),
                s.width,
                s.min_width,
                s.max_width,
            )
        } else {
            (
                s.border_bottom_width > 0.0 || s.padding_bottom != Length::Px(0.0),
                s.height,
                s.min_height,
                s.max_height,
            )
        };
        if has_edge_strut
            || crate::block_flow::bfc::establishes_bfc(child)
            || (block_len != Length::Auto && !is_self_collapsing(child, wm))
        {
            true
        } else {
            let mut natural_children_h = 0.0f32;
            for c in &child.children {
                natural_children_h += estimate_natural_block_size(c, wm);
            }
            let min_blocks = min_len != Length::Auto
                && min_len.to_px_with_viewport(fs, rfs, 0.0, 0.0) > natural_children_h + 0.001;
            let max_blocks = max_len != Length::Auto
                && max_len.to_px_with_viewport(fs, rfs, 0.0, 0.0) + 0.001 < natural_children_h;
            min_blocks || max_blocks
        }
    } else {
        false
    };
    if !has_strut {
        for c in child.children.iter_mut().rev() {
            if c.is_out_of_flow() {
                continue;
            }
            recursively_trim_block_end(c, wm, dir);
            if !is_self_collapsing(c, wm) {
                break;
            }
        }
    }
}

fn trim_flex_margins(
    root_box: &mut LayoutBox,
    in_flow_indices: &[usize],
    trim_block_start: bool,
    trim_block_end: bool,
    trim_inline_start: bool,
    trim_inline_end: bool,
    wm: WritingMode,
    dir: Direction,
) {
    let (is_column, is_wrap, container_main_limit) = match &root_box.style {
        Some(s) => {
            let col = matches!(
                s.flex_direction(),
                FlexDirection::Column | FlexDirection::ColumnReverse
            );
            let wrap = s.flex_wrap() != FlexWrap::NoWrap;
            let limit = if col {
                match s.height {
                    Length::Px(h) => h,
                    _ => f32::INFINITY,
                }
            } else {
                match s.width {
                    Length::Px(w) => w,
                    _ => f32::INFINITY,
                }
            };
            (col, wrap, limit)
        }
        None => (false, false, f32::INFINITY),
    };

    let mut lines: Vec<Vec<usize>> = Vec::new();
    if !is_wrap {
        lines.push(in_flow_indices.to_vec());
    } else {
        let mut cur_line = Vec::new();
        let mut cur_main = 0.0f32;
        for &idx in in_flow_indices {
            let item = &root_box.children[idx];
            let item_main = if is_column {
                item.style
                    .as_ref()
                    .and_then(|s| match s.height {
                        Length::Px(h) => Some(h),
                        _ => None,
                    })
                    .unwrap_or(50.0)
            } else {
                item.style
                    .as_ref()
                    .and_then(|s| match s.width {
                        Length::Px(w) => Some(w),
                        _ => None,
                    })
                    .unwrap_or(50.0)
            };

            if !cur_line.is_empty() && cur_main + item_main > container_main_limit + 0.1 {
                lines.push(std::mem::take(&mut cur_line));
                cur_main = 0.0;
            }
            cur_line.push(idx);
            cur_main += item_main;
        }
        if !cur_line.is_empty() {
            lines.push(cur_line);
        }
    }

    if lines.is_empty() {
        return;
    }

    let first_line = lines[0].clone();
    let last_line = lines[lines.len() - 1].clone();

    if !is_column {
        // Flex Row: cross axis = block, main axis = inline
        if trim_block_start {
            for idx in first_line {
                zero_container_block_start(&mut root_box.children[idx], wm, dir);
            }
        }
        if trim_block_end {
            for idx in last_line {
                zero_container_block_end(&mut root_box.children[idx], wm, dir);
            }
        }
        if trim_inline_start {
            for line in &lines {
                if let Some(&first_idx) = line.first() {
                    zero_container_inline_start(&mut root_box.children[first_idx], wm, dir);
                }
            }
        }
        if trim_inline_end {
            for line in &lines {
                if let Some(&last_idx) = line.last() {
                    zero_container_inline_end(&mut root_box.children[last_idx], wm, dir);
                }
            }
        }
    } else {
        // Flex Column: main axis = block, cross axis = inline
        if trim_block_start {
            for line in &lines {
                if let Some(&first_idx) = line.first() {
                    zero_container_block_start(&mut root_box.children[first_idx], wm, dir);
                }
            }
        }
        if trim_block_end {
            for line in &lines {
                if let Some(&last_idx) = line.last() {
                    zero_container_block_end(&mut root_box.children[last_idx], wm, dir);
                }
            }
        }
        if trim_inline_start {
            for idx in first_line {
                zero_container_inline_start(&mut root_box.children[idx], wm, dir);
            }
        }
        if trim_inline_end {
            for idx in last_line {
                zero_container_inline_end(&mut root_box.children[idx], wm, dir);
            }
        }
    }
}

fn trim_grid_margins(
    root_box: &mut LayoutBox,
    in_flow_indices: &[usize],
    trim_block_start: bool,
    trim_block_end: bool,
    trim_inline_start: bool,
    trim_inline_end: bool,
    wm: WritingMode,
    dir: Direction,
) {
    let col_count = root_box
        .style
        .as_ref()
        .map(|s| s.grid_template_columns().len().max(1))
        .unwrap_or(1);

    // Simulate placement of grid items into tracks
    let mut occupied = vec![vec![false; col_count.max(16)]; 64];
    let mut placements: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut cur_row = 0;
    let mut cur_col = 0;
    let mut max_end_row = 0;
    let mut min_start_row = usize::MAX;
    let mut min_start_col = usize::MAX;
    let mut max_end_col = 0;

    for &idx in in_flow_indices {
        let child = &root_box.children[idx];
        let r_start = child
            .style
            .as_ref()
            .and_then(|s| match &s.grid_row_start() {
                mango_css::values::GridPlacement::Line(n) if *n > 0 => Some((*n as usize) - 1),
                _ => None,
            });
        let c_start = child
            .style
            .as_ref()
            .and_then(|s| match &s.grid_column_start() {
                mango_css::values::GridPlacement::Line(n) if *n > 0 => Some((*n as usize) - 1),
                _ => None,
            });
        let r_span = child
            .style
            .as_ref()
            .and_then(|s| match &s.grid_row_end() {
                mango_css::values::GridPlacement::Span(n) => Some(*n as usize),
                _ => match &s.grid_row_start() {
                    mango_css::values::GridPlacement::Span(n) => Some(*n as usize),
                    _ => None,
                },
            })
            .unwrap_or(1)
            .max(1);
        let c_span = child
            .style
            .as_ref()
            .and_then(|s| match &s.grid_column_end() {
                mango_css::values::GridPlacement::Span(n) => Some(*n as usize),
                _ => match &s.grid_column_start() {
                    mango_css::values::GridPlacement::Span(n) => Some(*n as usize),
                    _ => None,
                },
            })
            .unwrap_or(1)
            .max(1)
            .min(col_count);

        let (row, col) = if let (Some(r), Some(c)) = (r_start, c_start) {
            (r, c)
        } else {
            while cur_col + c_span > col_count
                || (0..c_span).any(|dc| occupied[cur_row][cur_col + dc])
            {
                cur_col += 1;
                if cur_col >= col_count {
                    cur_col = 0;
                    cur_row += 1;
                    while cur_row + r_span >= occupied.len() {
                        occupied.push(vec![false; col_count.max(16)]);
                    }
                }
            }
            (cur_row, cur_col)
        };

        while row + r_span >= occupied.len() {
            occupied.push(vec![false; col_count.max(16)]);
        }
        for dr in 0..r_span {
            for dc in 0..c_span {
                if row + dr < occupied.len() && col + dc < occupied[row + dr].len() {
                    occupied[row + dr][col + dc] = true;
                }
            }
        }
        placements.push((row, col, r_span, c_span));
        min_start_row = min_start_row.min(row);
        min_start_col = min_start_col.min(col);
        max_end_row = max_end_row.max(row + r_span);
        max_end_col = max_end_col.max(col + c_span);
        cur_col = col + c_span;
        if cur_col >= col_count {
            cur_col = 0;
            cur_row = row + 1;
        }
    }

    let is_auto_fit = root_box.style.as_ref().is_some_and(|s| {
        s.grid_template_columns()
            .iter()
            .any(|t| matches!(t, mango_css::values::GridTrackSize::RepeatAutoFit(_)))
            || s.grid_template_rows()
                .iter()
                .any(|t| matches!(t, mango_css::values::GridTrackSize::RepeatAutoFit(_)))
    });

    for (item_pos, &idx) in in_flow_indices.iter().enumerate() {
        let (row, col, r_span, c_span) = placements[item_pos];
        let is_first_row = if is_auto_fit {
            row == min_start_row
        } else {
            row == 0
        };
        let is_last_row = row + r_span == max_end_row;
        let is_first_col = if is_auto_fit {
            col == min_start_col
        } else {
            col == 0
        };
        let is_last_col = col + c_span >= col_count || col + c_span == max_end_col;

        let child = &mut root_box.children[idx];
        if trim_block_start && is_first_row {
            zero_container_block_start(child, wm, dir);
        }
        if trim_block_end && is_last_row {
            zero_container_block_end(child, wm, dir);
        }
        if trim_inline_start && is_first_col {
            zero_container_inline_start(child, wm, dir);
        }
        if trim_inline_end && is_last_col {
            zero_container_inline_end(child, wm, dir);
        }
    }
}

pub(crate) fn is_self_collapsing(b: &LayoutBox, wm: WritingMode) -> bool {
    if b.is_inline() {
        return crate::block_flow::margins::is_empty_inline_for_collapsing(b);
    }
    let pos = b
        .style
        .as_ref()
        .map(|s| s.position)
        .unwrap_or(Position::Static);
    if matches!(pos, Position::Absolute | Position::Fixed) {
        return false;
    }
    let style = match &b.style {
        Some(s) => s,
        None => {
            return b.children.is_empty() || b.children.iter().all(|c| is_self_collapsing(c, wm));
        }
    };
    let (block_len, min_block_len, pad_start, pad_end, border_start, border_end) =
        if wm.is_vertical() {
            (
                style.width,
                style.min_width,
                style.padding_left,
                style.padding_right,
                style.border_left_width,
                style.border_right_width,
            )
        } else {
            (
                style.height,
                style.min_height,
                style.padding_top,
                style.padding_bottom,
                style.border_top_width,
                style.border_bottom_width,
            )
        };
    if block_len != Length::Auto && block_len != Length::Px(0.0) {
        return false;
    }
    if min_block_len != Length::Auto && min_block_len != Length::Px(0.0) {
        return false;
    }
    if pad_start != Length::Px(0.0)
        || pad_end != Length::Px(0.0)
        || border_start > 0.0
        || border_end > 0.0
    {
        return false;
    }
    if crate::block_flow::bfc::establishes_bfc(b) {
        return false;
    }
    b.children.is_empty() || b.children.iter().all(|c| is_self_collapsing(c, wm))
}

fn zero_container_block_start(child: &mut LayoutBox, wm: WritingMode, _dir: Direction) {
    match wm {
        WritingMode::HorizontalTb => zero_margin_top(child),
        WritingMode::VerticalRl | WritingMode::SidewaysRl => zero_margin_right(child),
        WritingMode::VerticalLr | WritingMode::SidewaysLr => zero_margin_left(child),
    }
}

fn zero_container_block_end(child: &mut LayoutBox, wm: WritingMode, _dir: Direction) {
    match wm {
        WritingMode::HorizontalTb => zero_margin_bottom(child),
        WritingMode::VerticalRl | WritingMode::SidewaysRl => zero_margin_left(child),
        WritingMode::VerticalLr | WritingMode::SidewaysLr => zero_margin_right(child),
    }
}

fn zero_container_inline_start(child: &mut LayoutBox, wm: WritingMode, dir: Direction) {
    match wm {
        WritingMode::HorizontalTb => {
            if dir == Direction::Rtl {
                zero_margin_right(child);
            } else {
                zero_margin_left(child);
            }
        }
        WritingMode::VerticalRl
        | WritingMode::SidewaysRl
        | WritingMode::VerticalLr
        | WritingMode::SidewaysLr => {
            if dir == Direction::Rtl {
                zero_margin_bottom(child);
            } else {
                zero_margin_top(child);
            }
        }
    }
}

fn zero_container_inline_end(child: &mut LayoutBox, wm: WritingMode, dir: Direction) {
    match wm {
        WritingMode::HorizontalTb => {
            if dir == Direction::Rtl {
                zero_margin_left(child);
            } else {
                zero_margin_right(child);
            }
        }
        WritingMode::VerticalRl
        | WritingMode::SidewaysRl
        | WritingMode::VerticalLr
        | WritingMode::SidewaysLr => {
            if dir == Direction::Rtl {
                zero_margin_top(child);
            } else {
                zero_margin_bottom(child);
            }
        }
    }
}

fn zero_margin_top(child: &mut LayoutBox) {
    child.trimmed_margins.top = true;
    child.dimensions.margin.top = 0.0;
}

fn zero_margin_bottom(child: &mut LayoutBox) {
    child.trimmed_margins.bottom = true;
    child.dimensions.margin.bottom = 0.0;
}

fn zero_margin_left(child: &mut LayoutBox) {
    child.trimmed_margins.left = true;
    child.dimensions.margin.left = 0.0;
}

fn zero_margin_right(child: &mut LayoutBox) {
    child.trimmed_margins.right = true;
    child.dimensions.margin.right = 0.0;
}
