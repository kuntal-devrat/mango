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
                    let cb_is_rl =
                        matches!(cb_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl);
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
                    let cb_is_rl =
                        matches!(cb_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl);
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
                let (r, _) =
                    resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Safe)
            }
            AlignSelf::SafeSelfEnd => {
                let mut s = (*style).clone();
                s.rare_flex_mut().align_self = AlignSelf::SelfEnd;
                let (r, _) =
                    resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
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
                let (r, _) =
                    resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Unsafe)
            }
            AlignSelf::UnsafeSelfEnd => {
                let mut s = (*style).clone();
                s.rare_flex_mut().align_self = AlignSelf::SelfEnd;
                let (r, _) =
                    resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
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
            JustifySelf::Left | JustifySelf::SafeLeft | JustifySelf::UnsafeLeft => {
                let ov = match justify {
                    JustifySelf::SafeLeft => OverflowMode::Safe,
                    JustifySelf::UnsafeLeft => OverflowMode::Unsafe,
                    _ => OverflowMode::Default,
                };
                if cb_wm.is_vertical() {
                    (ResolvedAlignment::Start, ov)
                } else if cb_dir == Direction::Rtl {
                    (ResolvedAlignment::End, ov)
                } else {
                    (ResolvedAlignment::Start, ov)
                }
            }
            JustifySelf::Right | JustifySelf::SafeRight | JustifySelf::UnsafeRight => {
                let ov = match justify {
                    JustifySelf::SafeRight => OverflowMode::Safe,
                    JustifySelf::UnsafeRight => OverflowMode::Unsafe,
                    _ => OverflowMode::Default,
                };
                if cb_wm.is_vertical() {
                    (ResolvedAlignment::End, ov)
                } else if cb_dir == Direction::Rtl {
                    (ResolvedAlignment::Start, ov)
                } else {
                    (ResolvedAlignment::End, ov)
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
                let (r, _) =
                    resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Safe)
            }
            JustifySelf::SafeSelfEnd => {
                let mut s = (*style).clone();
                s.rare_flex_mut().justify_self = JustifySelf::SelfEnd;
                let (r, _) =
                    resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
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
                let (r, _) =
                    resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
                (r, OverflowMode::Unsafe)
            }
            JustifySelf::UnsafeSelfEnd => {
                let mut s = (*style).clone();
                s.rare_flex_mut().justify_self = JustifySelf::SelfEnd;
                let (r, _) =
                    resolve_alignment_axis(is_block_axis, &s, cb_wm, cb_dir, elem_wm, elem_dir);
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
    let effective_alignment = if overflow == OverflowMode::Safe && item_margin_box_size > imcb_size
    {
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

mod element;
pub(crate) use element::layout_positioned_element;
