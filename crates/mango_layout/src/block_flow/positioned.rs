use mango_core::Point;
use mango_css::values::{
    AlignSelf, BoxSizing, Direction, Display, JustifySelf, Length, Position, WritingMode,
};

use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::float::FloatContext;

pub use super::anchor::{
    clear_anchors, collect_anchors, get_anchor, register_anchor, resolve_anchor_coord,
};
use super::container::layout_block_children;
pub(crate) use super::relative::{
    apply_relative_offset, center_button_children, shift_descendants,
};
use super::sizing::{calculate_block_height, calculate_block_width};

/// Positions out-of-flow absolute and fixed children against the containing box's padding box.
pub fn layout_positioned_children(box_node: &mut LayoutBox, float_ctx: &mut FloatContext) {
    let cb = box_node.dimensions;
    layout_positioned_children_with_cb(box_node, &cb, float_ctx);
}

/// Positions out-of-flow children, resolving containing block according to CSS 2.1 § 10.1:
/// an element with `position: static` does not establish a containing block for `absolute` children.
pub fn layout_positioned_children_with_cb(
    box_node: &mut LayoutBox,
    containing_block: &Dimensions,
    float_ctx: &mut FloatContext,
) {
    if box_node.children.is_empty() || crate::scratchpad::is_intrinsic_measuring() {
        return;
    }

    let traps = |s: &mango_css::ComputedStyle| {
        !s.transform().is_identity()
            || !s.filter().is_empty()
            || !s.backdrop_filter().is_empty()
            || matches!(
                s.contain(),
                mango_css::values::Contain::Paint
                    | mango_css::values::Contain::Strict
                    | mango_css::values::Contain::Layout
                    | mango_css::values::Contain::Content
            )
            || s.will_change()
    };
    let box_traps_fixed = box_node.style.as_ref().map(|s| traps(s)).unwrap_or(false);
    // Memoized per box (and reset whenever styles change), unlike the previous
    // uncached recursive scan that ran for every block during layout.
    let has_pos_child = box_node.has_positioned_descendant();

    let is_positioned_ancestor = box_node
        .style
        .as_ref()
        .map(|s| !matches!(s.position, Position::Static) || traps(s))
        .unwrap_or(false);

    let cb_wm = if is_positioned_ancestor {
        box_node
            .style
            .as_ref()
            .map(|s| s.writing_mode)
            .unwrap_or(WritingMode::HorizontalTb)
    } else {
        box_node
            .containing_block_writing_mode
            .unwrap_or(WritingMode::HorizontalTb)
    };
    let cb_dir = if is_positioned_ancestor {
        box_node
            .style
            .as_ref()
            .map(|s| s.direction)
            .unwrap_or(Direction::Ltr)
    } else {
        box_node
            .containing_block_direction
            .unwrap_or(Direction::Ltr)
    };

    if !has_pos_child
        && !box_traps_fixed
        && box_node.fixed_containing_block.is_none()
        && cb_wm == WritingMode::HorizontalTb
        && cb_dir == Direction::Ltr
    {
        return;
    }

    let needs_anchors = has_pos_child
        && box_node.children.iter().any(|c| {
            c.style.as_ref().is_some_and(|s| {
                matches!(s.top, Length::Anchor { .. })
                    || matches!(s.bottom, Length::Anchor { .. })
                    || matches!(s.left, Length::Anchor { .. })
                    || matches!(s.right, Length::Anchor { .. })
                    || s.position_anchor().is_some()
            })
        });
    if needs_anchors {
        collect_anchors(box_node);
    }
    let container_dims = if is_positioned_ancestor {
        box_node.dimensions
    } else {
        *containing_block
    };
    for child in box_node.children.iter_mut() {
        if box_traps_fixed {
            child.fixed_containing_block = Some(box_node.dimensions);
        } else if child.fixed_containing_block.is_none() {
            child.fixed_containing_block = box_node.fixed_containing_block;
        }
        let child_pos = child
            .style
            .as_ref()
            .map(|s| s.position)
            .unwrap_or(Position::Static);
        if matches!(child_pos, Position::Absolute | Position::Fixed) {
            if child.containing_inline_id.is_some() {
                continue;
            }
            child.containing_block_writing_mode = Some(cb_wm);
            child.containing_block_direction = Some(cb_dir);
            let child_custom_cb = if child.containing_inline_id.is_some() {
                child.custom_containing_block
            } else {
                None
            };
            let cb = if let Some(ref custom_cb) = child_custom_cb {
                custom_cb
            } else {
                &container_dims
            };
            layout_positioned_element(child, cb, float_ctx);
        } else {
            child.containing_block_writing_mode = Some(cb_wm);
            child.containing_block_direction = Some(cb_dir);
            let child_is_pos_ancestor = child
                .style
                .as_ref()
                .map(|s| !matches!(s.position, Position::Static) || traps(s))
                .unwrap_or(false);
            if !child_is_pos_ancestor {
                layout_positioned_children_with_cb(child, &container_dims, float_ctx);
            }
        }
    }
}

pub(crate) fn resolve_logical_insets(
    style: &mut mango_css::ComputedStyle,
    cb_wm: WritingMode,
    cb_dir: Direction,
) {
    let ibs = style.inset_block_start();
    let ibe = style.inset_block_end();
    let iis = style.inset_inline_start();
    let iie = style.inset_inline_end();

    if ibs.is_none() && ibe.is_none() && iis.is_none() && iie.is_none() {
        return;
    }

    match cb_wm {
        WritingMode::HorizontalTb => {
            if let Some(l) = ibs {
                style.top = l;
            }
            if let Some(l) = ibe {
                style.bottom = l;
            }
            if cb_dir == Direction::Rtl {
                if let Some(l) = iis {
                    style.right = l;
                }
                if let Some(l) = iie {
                    style.left = l;
                }
            } else {
                if let Some(l) = iis {
                    style.left = l;
                }
                if let Some(l) = iie {
                    style.right = l;
                }
            }
        }
        WritingMode::VerticalRl | WritingMode::SidewaysRl => {
            if let Some(l) = ibs {
                style.right = l;
            }
            if let Some(l) = ibe {
                style.left = l;
            }
            if cb_dir == Direction::Rtl {
                if let Some(l) = iis {
                    style.bottom = l;
                }
                if let Some(l) = iie {
                    style.top = l;
                }
            } else {
                if let Some(l) = iis {
                    style.top = l;
                }
                if let Some(l) = iie {
                    style.bottom = l;
                }
            }
        }
        WritingMode::VerticalLr | WritingMode::SidewaysLr => {
            if let Some(l) = ibs {
                style.left = l;
            }
            if let Some(l) = ibe {
                style.right = l;
            }
            if cb_dir == Direction::Rtl {
                if let Some(l) = iis {
                    style.bottom = l;
                }
                if let Some(l) = iie {
                    style.top = l;
                }
            } else {
                if let Some(l) = iis {
                    style.top = l;
                }
                if let Some(l) = iie {
                    style.bottom = l;
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResolvedAlignment {
    Start,
    End,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverflowMode {
    Default,
    Safe,
    Unsafe,
}

fn resolve_alignment_axis(
    is_block_axis: bool,
    style: &mango_css::ComputedStyle,
    cb_wm: WritingMode,
    cb_dir: Direction,
    elem_wm: WritingMode,
    elem_dir: Direction,
) -> (ResolvedAlignment, OverflowMode) {
    if is_block_axis {
        let align = style.align_self();
        match align {
            AlignSelf::Auto | AlignSelf::Normal | AlignSelf::Stretch => {
                (ResolvedAlignment::Start, OverflowMode::Default)
            }
            AlignSelf::FlexStart | AlignSelf::Start | AlignSelf::Baseline => {
                (ResolvedAlignment::Start, OverflowMode::Default)
            }
            AlignSelf::FlexEnd | AlignSelf::End | AlignSelf::LastBaseline => {
                (ResolvedAlignment::End, OverflowMode::Default)
            }
            AlignSelf::Center => (ResolvedAlignment::Center, OverflowMode::Default),
            AlignSelf::SelfStart => {
                let start_is_start = if cb_wm.is_vertical() {
                    let cb_is_rl = matches!(cb_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl);
                    let elem_is_rl = if elem_wm.is_vertical() {
                        matches!(elem_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl)
                    } else {
                        elem_dir == Direction::Rtl
                    };
                    cb_is_rl == elem_is_rl
                } else if elem_wm.is_vertical() {
                    elem_dir != Direction::Rtl && elem_wm != WritingMode::SidewaysLr
                } else {
                    true
                };
                if start_is_start {
                    (ResolvedAlignment::Start, OverflowMode::Default)
                } else {
                    (ResolvedAlignment::End, OverflowMode::Default)
                }
            }
            AlignSelf::SelfEnd => {
                let start_is_start = if cb_wm.is_vertical() {
                    let cb_is_rl = matches!(cb_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl);
                    let elem_is_rl = if elem_wm.is_vertical() {
                        matches!(elem_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl)
                    } else {
                        elem_dir == Direction::Rtl
                    };
                    cb_is_rl == elem_is_rl
                } else if elem_wm.is_vertical() {
                    elem_dir != Direction::Rtl && elem_wm != WritingMode::SidewaysLr
                } else {
                    true
                };
                if !start_is_start {
                    (ResolvedAlignment::Start, OverflowMode::Default)
                } else {
                    (ResolvedAlignment::End, OverflowMode::Default)
                }
            }
            AlignSelf::SafeCenter => (ResolvedAlignment::Center, OverflowMode::Safe),
            AlignSelf::SafeFlexStart | AlignSelf::SafeStart => {
                (ResolvedAlignment::Start, OverflowMode::Safe)
            }
            AlignSelf::SafeFlexEnd | AlignSelf::SafeEnd => {
                (ResolvedAlignment::End, OverflowMode::Safe)
            }
            AlignSelf::SafeSelfStart => {
                let mut s = (*style).clone();
                s.rare_flex_mut().align_self = AlignSelf::SelfStart;
                let (r, _) = resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Safe)
            }
            AlignSelf::SafeSelfEnd => {
                let mut s = (*style).clone();
                s.rare_flex_mut().align_self = AlignSelf::SelfEnd;
                let (r, _) = resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Safe)
            }
            AlignSelf::UnsafeCenter => (ResolvedAlignment::Center, OverflowMode::Unsafe),
            AlignSelf::UnsafeFlexStart | AlignSelf::UnsafeStart => {
                (ResolvedAlignment::Start, OverflowMode::Unsafe)
            }
            AlignSelf::UnsafeFlexEnd | AlignSelf::UnsafeEnd => {
                (ResolvedAlignment::End, OverflowMode::Unsafe)
            }
            AlignSelf::UnsafeSelfStart => {
                let mut s = (*style).clone();
                s.rare_flex_mut().align_self = AlignSelf::SelfStart;
                let (r, _) = resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Unsafe)
            }
            AlignSelf::UnsafeSelfEnd => {
                let mut s = (*style).clone();
                s.rare_flex_mut().align_self = AlignSelf::SelfEnd;
                let (r, _) = resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Unsafe)
            }
        }
    } else {
        // Inline axis
        let justify = style.justify_self();
        match justify {
            JustifySelf::Auto | JustifySelf::Normal | JustifySelf::Stretch => {
                (ResolvedAlignment::Start, OverflowMode::Default)
            }
            JustifySelf::FlexStart | JustifySelf::Start | JustifySelf::Baseline => {
                (ResolvedAlignment::Start, OverflowMode::Default)
            }
            JustifySelf::FlexEnd | JustifySelf::End | JustifySelf::LastBaseline => {
                (ResolvedAlignment::End, OverflowMode::Default)
            }
            JustifySelf::Center => (ResolvedAlignment::Center, OverflowMode::Default),
            JustifySelf::Left => {
                if cb_wm.is_vertical() {
                    (ResolvedAlignment::Start, OverflowMode::Default)
                } else if cb_dir == Direction::Rtl {
                    (ResolvedAlignment::End, OverflowMode::Default)
                } else {
                    (ResolvedAlignment::Start, OverflowMode::Default)
                }
            }
            JustifySelf::Right => {
                if cb_wm.is_vertical() {
                    (ResolvedAlignment::End, OverflowMode::Default)
                } else if cb_dir == Direction::Rtl {
                    (ResolvedAlignment::Start, OverflowMode::Default)
                } else {
                    (ResolvedAlignment::End, OverflowMode::Default)
                }
            }
            JustifySelf::SelfStart => {
                let start_is_start = if cb_wm.is_vertical() {
                    let cb_is_bottom = cb_dir == Direction::Rtl;
                    let elem_is_bottom = if elem_wm.is_vertical() {
                        elem_dir == Direction::Rtl || elem_wm == WritingMode::SidewaysLr
                    } else {
                        false
                    };
                    cb_is_bottom == elem_is_bottom
                } else {
                    let cb_is_right = cb_dir == Direction::Rtl;
                    let elem_is_right = if elem_wm.is_vertical() {
                        matches!(elem_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl)
                    } else {
                        elem_dir == Direction::Rtl
                    };
                    cb_is_right == elem_is_right
                };
                if start_is_start {
                    (ResolvedAlignment::Start, OverflowMode::Default)
                } else {
                    (ResolvedAlignment::End, OverflowMode::Default)
                }
            }
            JustifySelf::SelfEnd => {
                let start_is_start = if cb_wm.is_vertical() {
                    let cb_is_bottom = cb_dir == Direction::Rtl;
                    let elem_is_bottom = if elem_wm.is_vertical() {
                        elem_dir == Direction::Rtl || elem_wm == WritingMode::SidewaysLr
                    } else {
                        false
                    };
                    cb_is_bottom == elem_is_bottom
                } else {
                    let cb_is_right = cb_dir == Direction::Rtl;
                    let elem_is_right = if elem_wm.is_vertical() {
                        matches!(elem_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl)
                    } else {
                        elem_dir == Direction::Rtl
                    };
                    cb_is_right == elem_is_right
                };
                if !start_is_start {
                    (ResolvedAlignment::Start, OverflowMode::Default)
                } else {
                    (ResolvedAlignment::End, OverflowMode::Default)
                }
            }
            JustifySelf::SafeCenter => (ResolvedAlignment::Center, OverflowMode::Safe),
            JustifySelf::SafeFlexStart | JustifySelf::SafeStart => {
                (ResolvedAlignment::Start, OverflowMode::Safe)
            }
            JustifySelf::SafeFlexEnd | JustifySelf::SafeEnd => {
                (ResolvedAlignment::End, OverflowMode::Safe)
            }
            JustifySelf::SafeSelfStart => {
                let mut s = (*style).clone();
                s.rare_flex_mut().justify_self = JustifySelf::SelfStart;
                let (r, _) = resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Safe)
            }
            JustifySelf::SafeSelfEnd => {
                let mut s = (*style).clone();
                s.rare_flex_mut().justify_self = JustifySelf::SelfEnd;
                let (r, _) = resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Safe)
            }
            JustifySelf::UnsafeCenter => (ResolvedAlignment::Center, OverflowMode::Unsafe),
            JustifySelf::UnsafeFlexStart | JustifySelf::UnsafeStart => {
                (ResolvedAlignment::Start, OverflowMode::Unsafe)
            }
            JustifySelf::UnsafeFlexEnd | JustifySelf::UnsafeEnd => {
                (ResolvedAlignment::End, OverflowMode::Unsafe)
            }
            JustifySelf::UnsafeSelfStart => {
                let mut s = (*style).clone();
                s.rare_flex_mut().justify_self = JustifySelf::SelfStart;
                let (r, _) = resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Unsafe)
            }
            JustifySelf::UnsafeSelfEnd => {
                let mut s = (*style).clone();
                s.rare_flex_mut().justify_self = JustifySelf::SelfEnd;
                let (r, _) = resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Unsafe)
            }
        }
    }
}

fn compute_aligned_offset(
    imcb_min: f32,
    imcb_max: f32,
    cb_min: f32,
    cb_max: f32,
    item_border_box_size: f32,
    margin_start: f32,
    margin_end: f32,
    alignment: ResolvedAlignment,
    overflow: OverflowMode,
    start_is_min_coord: bool,
) -> f32 {
    let item_margin_box_size = item_border_box_size + margin_start + margin_end;
    let imcb_size = (imcb_max - imcb_min).max(0.0);
    let limit_min = imcb_min.min(cb_min);
    let limit_max = imcb_max.max(cb_max);

    // If safe alignment and item overflows IMCB, fall back to Start
    let effective_alignment = if overflow == OverflowMode::Safe && item_margin_box_size > imcb_size {
        ResolvedAlignment::Start
    } else {
        alignment
    };

    let target_min = match (effective_alignment, start_is_min_coord) {
        (ResolvedAlignment::Start, true) | (ResolvedAlignment::End, false) => imcb_min,
        (ResolvedAlignment::End, true) | (ResolvedAlignment::Start, false) => {
            imcb_max - item_margin_box_size
        }
        (ResolvedAlignment::Center, _) => imcb_min + (imcb_size - item_margin_box_size) / 2.0,
    };

    let resolved_min = match overflow {
        OverflowMode::Unsafe => target_min,
        OverflowMode::Safe => {
            if start_is_min_coord {
                target_min.max(limit_min)
            } else {
                target_min.min(limit_max - item_margin_box_size)
            }
        }
        OverflowMode::Default => {
            if start_is_min_coord {
                let target_max = target_min + item_margin_box_size;
                if target_max > limit_max {
                    let shifted = target_min - (target_max - limit_max);
                    shifted.max(limit_min)
                } else if target_min < limit_min {
                    limit_min
                } else {
                    target_min
                }
            } else if target_min < limit_min {
                let shifted = target_min + (limit_min - target_min);
                shifted.min(limit_max - item_margin_box_size)
            } else if target_min + item_margin_box_size > limit_max {
                limit_max - item_margin_box_size
            } else {
                target_min
            }
        }
    };

    if start_is_min_coord {
        resolved_min + margin_start
    } else {
        resolved_min + margin_end
    }
}

/// Positions an out-of-flow absolute or fixed element against its containing block.
pub(crate) fn layout_positioned_element(
    box_node: &mut LayoutBox,
    containing_block: &Dimensions,
    float_ctx: &mut FloatContext,
) {
    if box_node.static_position.is_none() {
        box_node.static_position = Some(box_node.dimensions.content.origin);
    }
    let static_pt = box_node
        .static_position
        .unwrap_or(box_node.dimensions.content.origin);
    let static_x = static_pt.x;
    let static_y = static_pt.y;

    let style = box_node
        .style
        .clone()
        .unwrap_or_else(|| std::sync::Arc::new(mango_css::ComputedStyle::default()));
    let font_size = style.font_size;
    let root_font_size = style.root_font_size;
    let (vp_w, vp_h) = mango_css::values::get_current_viewport();

    let is_top_layer = (box_node.tag_name.as_deref() == Some("dialog")
        && box_node.get_attribute("open").is_some())
        || box_node.get_attribute("data-mango-popover-open") == Some("true")
        || box_node.get_attribute(":popover-open") == Some("true")
        || box_node.get_attribute("data-mango-popover-open") == Some("pending")
        || box_node.get_attribute(":popover-open") == Some("pending");

    let fixed_cb_storage;
    let custom_cb_copy = if box_node.containing_inline_id.is_some() {
        box_node.custom_containing_block
    } else {
        None
    };
    let fixed_cb_copy = box_node.fixed_containing_block;
    let cb = if let Some(ref custom_cb) = custom_cb_copy {
        custom_cb
    } else if style.position == Position::Fixed {
        if let Some(ref fcb) = fixed_cb_copy {
            fcb
        } else {
            fixed_cb_storage = Dimensions::new(mango_core::Rect::new(0.0, 0.0, vp_w, vp_h));
            &fixed_cb_storage
        }
    } else if is_top_layer {
        fixed_cb_storage = Dimensions::new(mango_core::Rect::new(0.0, 0.0, vp_w, vp_h));
        &fixed_cb_storage
    } else {
        containing_block
    };

    let pad_box = if let Some(ref custom_cb) = custom_cb_copy {
        custom_cb.padding_box()
    } else if (style.position == Position::Fixed && fixed_cb_copy.is_none()) || is_top_layer {
        mango_core::Rect::new(0.0, 0.0, vp_w, vp_h)
    } else {
        cb.padding_box()
    };

    let cb_wm = if style.position == Position::Fixed && custom_cb_copy.is_none() && !is_top_layer {
        WritingMode::HorizontalTb
    } else {
        box_node
            .containing_block_writing_mode
            .unwrap_or(WritingMode::HorizontalTb)
    };
    let cb_dir = box_node
        .containing_block_direction
        .unwrap_or(style.direction);

    let mut style_mut = (*style).clone();
    let elem_wm = style_mut.writing_mode;
    let elem_dir = style_mut.direction;
    resolve_logical_insets(&mut style_mut, cb_wm, elem_dir);
    let style = std::sync::Arc::new(style_mut);
    box_node.style = Some(style.clone());

    let is_x_block_axis = cb_wm.is_vertical();
    let start_is_min_x = if is_x_block_axis {
        !matches!(cb_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl)
    } else {
        cb_dir != Direction::Rtl
    };

    let is_y_block_axis = !cb_wm.is_vertical();
    let start_is_min_y = if is_y_block_axis {
        true
    } else {
        cb_dir != Direction::Rtl
    };

    let mut abspos_cb = Dimensions::new(pad_box);
    abspos_cb.writing_mode = cb_wm;
    abspos_cb.direction = cb_dir;
    let sizing_cb = if style.position == Position::Absolute {
        &abspos_cb
    } else {
        cb
    };

    calculate_block_width(box_node, sizing_cb);
    if style.height != Length::Auto {
        calculate_block_height(box_node, sizing_cb);
    }

    let pad_w = pad_box.width();
    let pad_h = pad_box.height();

    let implicit_anchor = box_node.get_attribute("anchor").map(str::to_string);
    let default_anchor = style
        .position_anchor()
        .filter(|a| *a != "auto")
        .or(implicit_anchor.as_deref());

    let calc_left_px = |l: &Length| -> f32 {
        if let Some(target_x) = resolve_anchor_coord(l, true, default_anchor) {
            target_x - pad_box.x()
        } else {
            l.to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
        }
    };
    let calc_right_px = |l: &Length| -> f32 {
        if let Some(target_x) = resolve_anchor_coord(l, true, default_anchor) {
            pad_box.right() - target_x
        } else {
            l.to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
        }
    };
    let calc_top_px = |l: &Length| -> f32 {
        if let Some(target_y) = resolve_anchor_coord(l, false, default_anchor) {
            target_y - pad_box.y()
        } else {
            l.to_px_with_viewport(font_size, root_font_size, pad_h, pad_h)
        }
    };
    let calc_bottom_px = |l: &Length| -> f32 {
        if let Some(target_y) = resolve_anchor_coord(l, false, default_anchor) {
            pad_box.bottom() - target_y
        } else {
            l.to_px_with_viewport(font_size, root_font_size, pad_h, pad_h)
        }
    };
    let is_table =
        matches!(style.display, Display::Table) || box_node.tag_name.as_deref() == Some("table");
    let (allows_stretch_w, allows_stretch_h) = if cb_wm.is_vertical() {
        (
            !is_table && matches!(style.align_self(), AlignSelf::Auto | AlignSelf::Stretch),
            !is_table
                && matches!(
                    style.justify_self(),
                    JustifySelf::Auto | JustifySelf::Stretch
                ),
        )
    } else {
        (
            !is_table
                && matches!(
                    style.justify_self(),
                    JustifySelf::Auto | JustifySelf::Stretch
                ),
            !is_table && matches!(style.align_self(), AlignSelf::Auto | AlignSelf::Stretch),
        )
    };

    // 1. Horizontal positioning (CSS 2.1 § 10.3.7)
    let is_left_auto = style.left == Length::Auto;
    let is_right_auto = style.right == Length::Auto;
    let is_margin_l_auto = style.margin_left == Length::Auto;
    let is_margin_r_auto = style.margin_right == Length::Auto;

    let margin_l = if is_margin_l_auto {
        0.0
    } else {
        style
            .margin_left
            .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
    };
    let margin_r = if is_margin_r_auto {
        0.0
    } else {
        style
            .margin_right
            .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
    };

    // If both left and right are specified and width is auto, width expands to fill the span
    let has_left_right_auto_width =
        !is_left_auto && !is_right_auto && style.width == Length::Auto && allows_stretch_w;
    let mut stretched_w = None;
    if has_left_right_auto_width {
        let non_content_h = box_node.dimensions.padding.left
            + box_node.dimensions.padding.right
            + box_node.dimensions.border.left
            + box_node.dimensions.border.right;
        let left_px = calc_left_px(&style.left);
        let right_px = calc_right_px(&style.right);
        let tentative_w =
            (pad_w - left_px - right_px - margin_l - margin_r - non_content_h).max(0.0);
        let mut clamped_w = tentative_w;
        if style.max_width != Length::Auto {
            let max_w =
                style
                    .max_width
                    .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h);
            let max_content_w = if style.box_sizing == BoxSizing::BorderBox {
                (max_w - non_content_h).max(0.0)
            } else {
                max_w
            };
            clamped_w = clamped_w.min(max_content_w);
        }
        if style.min_width != Length::Auto {
            let min_w =
                style
                    .min_width
                    .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h);
            let min_content_w = if style.box_sizing == BoxSizing::BorderBox {
                (min_w - non_content_h).max(0.0)
            } else {
                min_w
            };
            clamped_w = clamped_w.max(min_content_w);
        }
        box_node.dimensions.content.size.width = clamped_w;
        stretched_w = Some(clamped_w);
    }

    // 2. Vertical positioning (CSS 2.1 § 10.6.4)
    let is_top_auto = style.top == Length::Auto;
    let is_bottom_auto = style.bottom == Length::Auto;
    let is_margin_t_auto = style.margin_top == Length::Auto;
    let is_margin_b_auto = style.margin_bottom == Length::Auto;

    // In CSS 2.1 §8.3, percentage margins are relative to containing block WIDTH (pad_w)
    let margin_t = if is_margin_t_auto {
        0.0
    } else {
        style
            .margin_top
            .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
    };
    let margin_b = if is_margin_b_auto {
        0.0
    } else {
        style
            .margin_bottom
            .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
    };

    // If both top and bottom are specified and height is auto, height expands to fill the span
    let has_top_bottom_auto_height =
        !is_top_auto && !is_bottom_auto && style.height == Length::Auto && allows_stretch_h;
    let mut stretched_h = None;
    if has_top_bottom_auto_height {
        let non_content_v = box_node.dimensions.padding.top
            + box_node.dimensions.padding.bottom
            + box_node.dimensions.border.top
            + box_node.dimensions.border.bottom;
        let top_px = calc_top_px(&style.top);
        let bottom_px = calc_bottom_px(&style.bottom);
        let tentative_h =
            (pad_h - top_px - bottom_px - margin_t - margin_b - non_content_v).max(0.0);
        let mut clamped_h = tentative_h;
        if style.max_height != Length::Auto {
            let max_h =
                style
                    .max_height
                    .to_px_with_viewport(font_size, root_font_size, pad_h, pad_h);
            let max_content_h = if style.box_sizing == BoxSizing::BorderBox {
                (max_h - non_content_v).max(0.0)
            } else {
                max_h
            };
            clamped_h = clamped_h.min(max_content_h);
        }
        if style.min_height != Length::Auto {
            let min_h =
                style
                    .min_height
                    .to_px_with_viewport(font_size, root_font_size, pad_h, pad_h);
            let min_content_h = if style.box_sizing == BoxSizing::BorderBox {
                (min_h - non_content_v).max(0.0)
            } else {
                min_h
            };
            clamped_h = clamped_h.max(min_content_h);
        }
        box_node.dimensions.content.size.height = clamped_h;
        stretched_h = Some(clamped_h);
    }

    let border_box_w = box_node.dimensions.border_box().width();
    let border_box_h = box_node.dimensions.border_box().height();

    let is_bottom_anchored_static_y = box_node.is_static_bottom_anchored;

    let border_box_x = if !is_left_auto && !is_right_auto {
        let left_px = calc_left_px(&style.left);
        let right_px = calc_right_px(&style.right);
        if is_margin_l_auto && is_margin_r_auto {
            let free_space = pad_w - left_px - right_px - border_box_w;
            let m = (free_space / 2.0).max(0.0);
            box_node.dimensions.margin.left = m;
            box_node.dimensions.margin.right = m;
            pad_box.x() + left_px + m
        } else if is_margin_l_auto {
            let m = (pad_w - left_px - right_px - border_box_w - margin_r).max(0.0);
            box_node.dimensions.margin.left = m;
            box_node.dimensions.margin.right = margin_r;
            pad_box.x() + left_px + m
        } else if is_margin_r_auto {
            box_node.dimensions.margin.left = margin_l;
            box_node.dimensions.margin.right =
                (pad_w - left_px - right_px - border_box_w - margin_l).max(0.0);
            pad_box.x() + left_px + margin_l
        } else {
            box_node.dimensions.margin.left = margin_l;
            box_node.dimensions.margin.right = margin_r;
            let (align_x, overflow_x) = resolve_alignment_axis(
                is_x_block_axis,
                &style,
                cb_wm,
                cb_dir,
                elem_wm,
                elem_dir,
            );
            compute_aligned_offset(
                pad_box.x() + left_px,
                pad_box.right() - right_px,
                pad_box.x(),
                pad_box.right(),
                border_box_w,
                if start_is_min_x { margin_l } else { margin_r },
                if start_is_min_x { margin_r } else { margin_l },
                align_x,
                overflow_x,
                start_is_min_x,
            )
        }
    } else if !is_left_auto {
        let left_px = calc_left_px(&style.left);
        box_node.dimensions.margin.left = margin_l;
        box_node.dimensions.margin.right = margin_r;
        pad_box.x() + left_px + margin_l
    } else if !is_right_auto {
        let right_px = calc_right_px(&style.right);
        box_node.dimensions.margin.left = margin_l;
        box_node.dimensions.margin.right = margin_r;
        pad_box.right() - right_px - margin_r - border_box_w
    } else {
        box_node.dimensions.margin.left = margin_l;
        box_node.dimensions.margin.right = margin_r;
        let base_x = if is_top_layer {
            match style.writing_mode {
                WritingMode::HorizontalTb => {
                    if style.direction == Direction::Rtl {
                        pad_box.right() - border_box_w
                    } else {
                        pad_box.left()
                    }
                }
                WritingMode::VerticalRl | WritingMode::SidewaysRl => pad_box.right() - border_box_w,
                WritingMode::VerticalLr | WritingMode::SidewaysLr => pad_box.left(),
            }
        } else if box_node.containing_inline_id.is_some()
            || static_x != 0.0
            || containing_block.content.x() == 0.0
        {
            if !style.writing_mode.is_vertical() && is_bottom_anchored_static_y {
                static_x - border_box_w
            } else {
                static_x
            }
        } else {
            containing_block.content.x()
        };
        base_x + margin_l
    };

    let is_bottom_anchored_auto_height =
        is_top_auto && !is_bottom_auto && style.height == Length::Auto;

    let border_box_y = if !is_top_auto && !is_bottom_auto {
        let top_px = calc_top_px(&style.top);
        let bottom_px = calc_bottom_px(&style.bottom);
        if is_margin_t_auto && is_margin_b_auto {
            let free_space = pad_h - top_px - bottom_px - border_box_h;
            let m = (free_space / 2.0).max(0.0);
            box_node.dimensions.margin.top = m;
            box_node.dimensions.margin.bottom = m;
            pad_box.y() + top_px + m
        } else if is_margin_t_auto {
            let m = (pad_h - top_px - bottom_px - border_box_h - margin_b).max(0.0);
            box_node.dimensions.margin.top = m;
            box_node.dimensions.margin.bottom = margin_b;
            pad_box.y() + top_px + m
        } else if is_margin_b_auto {
            box_node.dimensions.margin.top = margin_t;
            box_node.dimensions.margin.bottom =
                (pad_h - top_px - bottom_px - border_box_h - margin_t).max(0.0);
            pad_box.y() + top_px + margin_t
        } else {
            box_node.dimensions.margin.top = margin_t;
            box_node.dimensions.margin.bottom = margin_b;
            let (align_y, overflow_y) = resolve_alignment_axis(
                is_y_block_axis,
                &style,
                cb_wm,
                cb_dir,
                elem_wm,
                elem_dir,
            );
            compute_aligned_offset(
                pad_box.y() + top_px,
                pad_box.bottom() - bottom_px,
                pad_box.y(),
                pad_box.bottom(),
                border_box_h,
                if start_is_min_y { margin_t } else { margin_b },
                if start_is_min_y { margin_b } else { margin_t },
                align_y,
                overflow_y,
                start_is_min_y,
            )
        }
    } else if !is_top_auto {
        let top_px = calc_top_px(&style.top);
        box_node.dimensions.margin.top = margin_t;
        box_node.dimensions.margin.bottom = margin_b;
        pad_box.y() + top_px + margin_t
    } else if !is_bottom_auto {
        let bottom_px = calc_bottom_px(&style.bottom);
        box_node.dimensions.margin.top = margin_t;
        box_node.dimensions.margin.bottom = margin_b;
        if is_bottom_anchored_auto_height {
            let base_y = if static_y >= containing_block.content.y() {
                static_y
            } else {
                containing_block.content.y()
            };
            base_y + margin_t
        } else {
            pad_box.bottom() - bottom_px - margin_b - border_box_h
        }
    } else {
        box_node.dimensions.margin.top = margin_t;
        box_node.dimensions.margin.bottom = margin_b;
        let base_y = if is_top_layer {
            match style.writing_mode {
                WritingMode::HorizontalTb => pad_box.top(),
                WritingMode::VerticalLr | WritingMode::VerticalRl => {
                    if style.direction == Direction::Rtl {
                        pad_box.bottom() - border_box_h
                    } else {
                        pad_box.top()
                    }
                }
                WritingMode::SidewaysLr => {
                    if style.direction == Direction::Ltr {
                        pad_box.bottom() - border_box_h
                    } else {
                        pad_box.top()
                    }
                }
                WritingMode::SidewaysRl => {
                    if style.direction == Direction::Rtl {
                        pad_box.bottom() - border_box_h
                    } else {
                        pad_box.top()
                    }
                }
            }
        } else if box_node.containing_inline_id.is_some()
            || static_y != 0.0
            || containing_block.content.y() == 0.0
        {
            if style.writing_mode.is_vertical() && is_bottom_anchored_static_y {
                static_y - border_box_h
            } else {
                static_y
            }
        } else {
            containing_block.content.y()
        };
        base_y + margin_t
    };

    let mut final_box_x = border_box_x;
    let mut final_box_y = border_box_y;

    // CSS Anchor Positioning & @position-try fallbacks
    let overflows = final_box_y + border_box_h > pad_box.bottom()
        || final_box_y < pad_box.top()
        || final_box_x + border_box_w > pad_box.right()
        || final_box_x < pad_box.x();

    if overflows && !style.position_try_fallbacks().is_empty() {
        for fallback in style.position_try_fallbacks() {
            let fb_clean = fallback.trim();
            if fb_clean.eq_ignore_ascii_case("flip-block") {
                if let Length::Anchor {
                    name_id,
                    side,
                    offset,
                } = style.top
                {
                    let flipped_side = match side {
                        mango_css::values::AnchorSide::Bottom => mango_css::values::AnchorSide::Top,
                        mango_css::values::AnchorSide::Top => mango_css::values::AnchorSide::Bottom,
                        s => s,
                    };
                    if let Some(target_y) = resolve_anchor_coord(
                        &Length::Anchor {
                            name_id,
                            side: flipped_side,
                            offset,
                        },
                        false,
                        default_anchor,
                    ) {
                        let test_y = if side == mango_css::values::AnchorSide::Bottom {
                            target_y - margin_b - border_box_h
                        } else {
                            target_y + margin_t
                        };
                        if test_y >= pad_box.top() && test_y + border_box_h <= pad_box.bottom() {
                            final_box_y = test_y;
                            break;
                        }
                    }
                }
            } else if fb_clean.eq_ignore_ascii_case("flip-inline") {
                if let Length::Anchor {
                    name_id,
                    side,
                    offset,
                } = style.left
                {
                    let flipped_side = match side {
                        mango_css::values::AnchorSide::Right => mango_css::values::AnchorSide::Left,
                        mango_css::values::AnchorSide::Left => mango_css::values::AnchorSide::Right,
                        s => s,
                    };
                    if let Some(target_x) = resolve_anchor_coord(
                        &Length::Anchor {
                            name_id,
                            side: flipped_side,
                            offset,
                        },
                        true,
                        default_anchor,
                    ) {
                        let test_x = if side == mango_css::values::AnchorSide::Right {
                            target_x - margin_r - border_box_w
                        } else {
                            target_x + margin_l
                        };
                        if test_x >= pad_box.x() && test_x + border_box_w <= pad_box.right() {
                            final_box_x = test_x;
                            break;
                        }
                    }
                }
            }
        }
    }

    // Set content box origin from border box origin before laying out children
    let content_x =
        final_box_x + box_node.dimensions.border.left + box_node.dimensions.padding.left;
    let content_y = final_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
    box_node.dimensions.content.origin = Point::new(content_x, content_y);

    let is_flex_or_grid = matches!(
        style.display,
        Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
    );

    if let Some(sh) = stretched_h {
        box_node.dimensions.content.size.height = sh;
    }
    if let Some(sw) = stretched_w {
        box_node.dimensions.content.size.width = sw;
    }

    if style.display == Display::Table || box_node.tag_name.as_deref() == Some("table") {
        crate::table_flow::layout_table(box_node, cb, float_ctx);
    } else if matches!(style.display, Display::Flex | Display::InlineFlex) {
        crate::flex_flow::layout_flex(box_node, cb, float_ctx);
        if let Some(sh) = stretched_h {
            box_node.dimensions.content.size.height = sh;
        }
        if let Some(sw) = stretched_w {
            box_node.dimensions.content.size.width = sw;
        }
    } else if style.display == Display::Grid || style.display == Display::InlineGrid {
        crate::grid_flow::layout_grid(box_node, cb, float_ctx);
    } else {
        layout_block_children(box_node, cb, float_ctx);
        if let Some(sh) = stretched_h {
            box_node.dimensions.content.size.height = sh;
        } else if !has_top_bottom_auto_height {
            calculate_block_height(box_node, cb);
        }
        if let Some(sw) = stretched_w {
            box_node.dimensions.content.size.width = sw;
        }
        center_button_children(box_node);
    }

    if is_bottom_anchored_auto_height {
        let bottom_px = calc_bottom_px(&style.bottom);
        let actual_border_box_h = box_node.dimensions.border_box().height();
        let actual_box_y = pad_box.bottom() - bottom_px - margin_b - actual_border_box_h;
        let actual_content_y =
            actual_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
        let dy = actual_content_y - box_node.dimensions.content.y();
        box_node.dimensions.content.origin.y = actual_content_y;
        shift_descendants(box_node, 0.0, dy);
    }

    if !is_top_auto && !is_bottom_auto && !has_top_bottom_auto_height {
        let top_px = calc_top_px(&style.top);
        let bottom_px = calc_bottom_px(&style.bottom);
        let actual_border_box_h = box_node.dimensions.border_box().height();
        let actual_box_y = if is_margin_t_auto && is_margin_b_auto {
            let free_space = (pad_h - top_px - bottom_px - actual_border_box_h).max(0.0);
            let m = free_space / 2.0;
            box_node.dimensions.margin.top = m;
            box_node.dimensions.margin.bottom = m;
            pad_box.y() + top_px + m
        } else if is_margin_t_auto {
            let m = (pad_h - top_px - bottom_px - actual_border_box_h - margin_b).max(0.0);
            box_node.dimensions.margin.top = m;
            box_node.dimensions.margin.bottom = margin_b;
            pad_box.y() + top_px + m
        } else if is_margin_b_auto {
            let m = (pad_h - top_px - bottom_px - actual_border_box_h - margin_t).max(0.0);
            box_node.dimensions.margin.top = margin_t;
            box_node.dimensions.margin.bottom = m;
            pad_box.y() + top_px + margin_t
        } else {
            box_node.dimensions.margin.top = margin_t;
            box_node.dimensions.margin.bottom = margin_b;
            let (align_y, overflow_y) = resolve_alignment_axis(
                is_y_block_axis,
                &style,
                cb_wm,
                cb_dir,
                elem_wm,
                elem_dir,
            );
            compute_aligned_offset(
                pad_box.y() + top_px,
                pad_box.bottom() - bottom_px,
                pad_box.y(),
                pad_box.bottom(),
                actual_border_box_h,
                if start_is_min_y { margin_t } else { margin_b },
                if start_is_min_y { margin_b } else { margin_t },
                align_y,
                overflow_y,
                start_is_min_y,
            )
        };
        let actual_content_y =
            actual_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
        let dy = actual_content_y - box_node.dimensions.content.y();
        if dy.abs() > 0.001 {
            box_node.dimensions.content.origin.y = actual_content_y;
            shift_descendants(box_node, 0.0, dy);
        }
    }

    if !is_left_auto && !is_right_auto && !has_left_right_auto_width {
        let left_px = calc_left_px(&style.left);
        let right_px = calc_right_px(&style.right);
        let actual_border_box_w = box_node.dimensions.border_box().width();
        let actual_box_x = if is_margin_l_auto && is_margin_r_auto {
            let free_space = (pad_w - left_px - right_px - actual_border_box_w).max(0.0);
            let m = free_space / 2.0;
            box_node.dimensions.margin.left = m;
            box_node.dimensions.margin.right = m;
            pad_box.x() + left_px + m
        } else if is_margin_l_auto {
            let m = (pad_w - left_px - right_px - actual_border_box_w - margin_r).max(0.0);
            box_node.dimensions.margin.left = m;
            box_node.dimensions.margin.right = margin_r;
            pad_box.x() + left_px + m
        } else if is_margin_r_auto {
            let m = (pad_w - left_px - right_px - actual_border_box_w - margin_l).max(0.0);
            box_node.dimensions.margin.left = margin_l;
            box_node.dimensions.margin.right = m;
            pad_box.x() + left_px + margin_l
        } else {
            box_node.dimensions.margin.left = margin_l;
            box_node.dimensions.margin.right = margin_r;
            let (align_x, overflow_x) = resolve_alignment_axis(
                is_x_block_axis,
                &style,
                cb_wm,
                cb_dir,
                elem_wm,
                elem_dir,
            );
            compute_aligned_offset(
                pad_box.x() + left_px,
                pad_box.right() - right_px,
                pad_box.x(),
                pad_box.right(),
                actual_border_box_w,
                if start_is_min_x { margin_l } else { margin_r },
                if start_is_min_x { margin_r } else { margin_l },
                align_x,
                overflow_x,
                start_is_min_x,
            )
        };
        let actual_content_x =
            actual_box_x + box_node.dimensions.border.left + box_node.dimensions.padding.left;
        let dx = actual_content_x - box_node.dimensions.content.x();
        if dx.abs() > 0.001 {
            box_node.dimensions.content.origin.x = actual_content_x;
            shift_descendants(box_node, dx, 0.0);
        }
    }

    let is_static_y = is_top_auto && is_bottom_auto;
    if is_static_y && !is_top_layer {
        if let Some(sp_rect) = box_node.static_position_rect {
            let (align_y, _) = resolve_alignment_axis(
                is_y_block_axis,
                &style,
                cb_wm,
                cb_dir,
                elem_wm,
                elem_dir,
            );
            let actual_border_box_h = box_node.dimensions.border_box().height();
            let actual_base_y = if is_y_block_axis {
                match align_y {
                    ResolvedAlignment::Start => sp_rect.y(),
                    ResolvedAlignment::End => sp_rect.y() - actual_border_box_h,
                    ResolvedAlignment::Center => sp_rect.y() - actual_border_box_h / 2.0,
                }
            } else {
                let span_h = sp_rect.height();
                if start_is_min_y {
                    match align_y {
                        ResolvedAlignment::Start => sp_rect.y(),
                        ResolvedAlignment::End => sp_rect.y() + span_h - actual_border_box_h,
                        ResolvedAlignment::Center => sp_rect.y() + (span_h - actual_border_box_h) / 2.0,
                    }
                } else {
                    match align_y {
                        ResolvedAlignment::Start => sp_rect.y() + span_h - actual_border_box_h,
                        ResolvedAlignment::End => sp_rect.y(),
                        ResolvedAlignment::Center => sp_rect.y() + (span_h - actual_border_box_h) / 2.0,
                    }
                }
            };
            let actual_box_y = actual_base_y + margin_t;
            let actual_content_y =
                actual_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
            let dy = actual_content_y - box_node.dimensions.content.y();
            if dy.abs() > 0.001 {
                box_node.dimensions.content.origin.y = actual_content_y;
                shift_descendants(box_node, 0.0, dy);
            }
        } else if style.writing_mode.is_vertical() && is_bottom_anchored_static_y {
            let actual_border_box_h = box_node.dimensions.border_box().height();
            let actual_box_y = static_y - actual_border_box_h + margin_t;
            let actual_content_y =
                actual_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
            let dy = actual_content_y - box_node.dimensions.content.y();
            if dy.abs() > 0.001 {
                box_node.dimensions.content.origin.y = actual_content_y;
                shift_descendants(box_node, 0.0, dy);
            }
        }
    }

    if let Some(name) = style.anchor_name() {
        register_anchor(name, box_node.dimensions.border_box());
    }
    collect_anchors(box_node);

    // Flex and Grid already lay out their out-of-flow positioned children at the end of their pass
    if !is_flex_or_grid {
        layout_positioned_children(box_node, float_ctx);
    }
}
