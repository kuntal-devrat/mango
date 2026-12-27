use mango_css::computed::ComputedStyle;
use mango_css::values::{AlignItems, AlignSelf, BoxSizing, JustifyContent, Length, Position};

use crate::box_tree::LayoutBox;

/// Returns whether a flex/alignment container or subject's start edge along the
/// given physical axis (`horizontal = true` -> X, `false` -> Y) lies at the far
/// (right or bottom) physical edge.
fn axis_start_is_far(
    wm: mango_css::values::WritingMode,
    dir: mango_css::values::Direction,
    horizontal_axis: bool,
) -> bool {
    use mango_css::values::{Direction, WritingMode};
    if horizontal_axis {
        match wm {
            WritingMode::HorizontalTb => dir == Direction::Rtl,
            WritingMode::VerticalRl | WritingMode::SidewaysRl => true,
            WritingMode::VerticalLr | WritingMode::SidewaysLr => false,
        }
    } else {
        match wm {
            WritingMode::HorizontalTb => false,
            WritingMode::VerticalRl | WritingMode::VerticalLr | WritingMode::SidewaysRl => {
                dir == Direction::Rtl
            }
            WritingMode::SidewaysLr => dir != Direction::Rtl,
        }
    }
}

/// Computes the spec-compliant static position for absolutely-positioned children
/// of a flex container (CSS Flexible Box Layout Module Level 1 § 4.1).
///
/// The static position of an abspos child is aligned within the flex container's
/// content box according to `justify-content` on the main axis and `align-self` / `align-items`
/// on the cross axis, taking into account writing modes and directional flow.
pub fn calculate_abspos_static_positions(
    container: &mut LayoutBox,
    style: &ComputedStyle,
    is_row: bool,
    _is_reverse: bool,
    container_x: f32,
    container_y: f32,
    content_width: f32,
    content_height: f32,
) {
    // `is_row` is the physical orientation of the main axis (`true` = horizontal).
    let main_is_horizontal = is_row;
    let main_start_far = axis_start_is_far(style.writing_mode, style.direction, main_is_horizontal);
    let is_flex_reverse = matches!(
        style.flex_direction(),
        mango_css::values::FlexDirection::RowReverse
            | mango_css::values::FlexDirection::ColumnReverse
    );
    let is_reverse = main_start_far ^ is_flex_reverse;
    let (main_size, cross_size) = if main_is_horizontal {
        (content_width, content_height)
    } else {
        (content_height, content_width)
    };

    for child in &mut container.children {
        let child_style = child.style_or_default();
        if !matches!(child_style.position, Position::Absolute | Position::Fixed) {
            continue;
        }

        let c_fs = child_style.font_size;
        let c_root_fs = child_style.root_font_size;

        let border_l = child_style.border_left_width;
        let border_r = child_style.border_right_width;
        let border_t = child_style.border_top_width;
        let border_b = child_style.border_bottom_width;

        let pad_l = child_style.padding_left.to_px_with_viewport(
            c_fs,
            c_root_fs,
            content_width,
            content_height,
        );
        let pad_r = child_style.padding_right.to_px_with_viewport(
            c_fs,
            c_root_fs,
            content_width,
            content_height,
        );
        let pad_t = child_style.padding_top.to_px_with_viewport(
            c_fs,
            c_root_fs,
            content_width,
            content_height,
        );
        let pad_b = child_style.padding_bottom.to_px_with_viewport(
            c_fs,
            c_root_fs,
            content_width,
            content_height,
        );

        let item_w = if child_style.width != Length::Auto {
            let raw_w = child_style.width.to_px_with_viewport(
                c_fs,
                c_root_fs,
                content_width,
                content_height,
            );
            if child_style.box_sizing == BoxSizing::BorderBox {
                (raw_w - pad_l - pad_r - border_l - border_r).max(0.0)
            } else {
                raw_w
            }
        } else {
            0.0
        };

        let item_h = if child_style.height != Length::Auto {
            let raw_h = child_style.height.to_px_with_viewport(
                c_fs,
                c_root_fs,
                content_height,
                content_height,
            );
            if child_style.box_sizing == BoxSizing::BorderBox {
                (raw_h - pad_t - pad_b - border_t - border_b).max(0.0)
            } else {
                raw_h
            }
        } else {
            0.0
        };

        let border_box_w = item_w + pad_l + pad_r + border_l + border_r;
        let border_box_h = item_h + pad_t + pad_b + border_t + border_b;

        let margin_l = if child_style.margin_left == Length::Auto {
            0.0
        } else {
            child_style.margin_left.to_px_with_viewport(
                c_fs,
                c_root_fs,
                content_width,
                content_height,
            )
        };
        let margin_r = if child_style.margin_right == Length::Auto {
            0.0
        } else {
            child_style.margin_right.to_px_with_viewport(
                c_fs,
                c_root_fs,
                content_width,
                content_height,
            )
        };
        let margin_t = if child_style.margin_top == Length::Auto {
            0.0
        } else {
            child_style.margin_top.to_px_with_viewport(
                c_fs,
                c_root_fs,
                content_width,
                content_height,
            )
        };
        let margin_b = if child_style.margin_bottom == Length::Auto {
            0.0
        } else {
            child_style.margin_bottom.to_px_with_viewport(
                c_fs,
                c_root_fs,
                content_width,
                content_height,
            )
        };

        let margin_box_w = border_box_w + margin_l + margin_r;
        let margin_box_h = border_box_h + margin_t + margin_b;

        let (item_main_size, item_cross_size) = if main_is_horizontal {
            (margin_box_w, margin_box_h)
        } else {
            (margin_box_h, margin_box_w)
        };

        // 1. Main axis alignment from justify-content. `start`/`end` follow the
        // writing mode, while `flex-start`/`flex-end` follow the flex direction.
        let free_main = main_size - item_main_size;
        let start_offset = if main_start_far ^ is_reverse {
            free_main
        } else {
            0.0
        };
        let end_offset = free_main - start_offset;
        let main_offset = match style.justify_content() {
            JustifyContent::Normal | JustifyContent::FlexStart | JustifyContent::SpaceBetween => {
                0.0
            }
            JustifyContent::FlexEnd => free_main,
            JustifyContent::Center | JustifyContent::SpaceAround | JustifyContent::SpaceEvenly => {
                free_main / 2.0
            }
            JustifyContent::Start => start_offset,
            JustifyContent::End => end_offset,
            JustifyContent::Left => {
                if is_row {
                    if is_reverse { free_main } else { 0.0 }
                } else {
                    start_offset
                }
            }
            JustifyContent::Right => {
                if is_row {
                    if is_reverse { 0.0 } else { free_main }
                } else if style.writing_mode.is_vertical()
                    && style.writing_mode != mango_css::values::WritingMode::SidewaysLr
                {
                    end_offset
                } else {
                    start_offset
                }
            }
        };

        let main_pos = if is_reverse {
            (main_size - item_main_size) - main_offset
        } else {
            main_offset
        };

        // 2. Cross axis alignment from align-self / align-items
        let align = match child_style.align_self() {
            AlignSelf::Auto => style.align_items(),
            AlignSelf::Normal | AlignSelf::Stretch => AlignItems::Stretch,
            AlignSelf::FlexStart => AlignItems::FlexStart,
            AlignSelf::FlexEnd => AlignItems::FlexEnd,
            AlignSelf::Center => AlignItems::Center,
            AlignSelf::Baseline => AlignItems::Baseline,
            AlignSelf::LastBaseline => AlignItems::LastBaseline,
            AlignSelf::Start => AlignItems::Start,
            AlignSelf::End => AlignItems::End,
            AlignSelf::SelfStart => AlignItems::SelfStart,
            AlignSelf::SelfEnd => AlignItems::SelfEnd,
            AlignSelf::SafeCenter => AlignItems::SafeCenter,
            AlignSelf::SafeFlexStart => AlignItems::SafeFlexStart,
            AlignSelf::SafeFlexEnd => AlignItems::SafeFlexEnd,
            AlignSelf::SafeStart => AlignItems::SafeStart,
            AlignSelf::SafeEnd => AlignItems::SafeEnd,
            AlignSelf::SafeSelfStart => AlignItems::SafeSelfStart,
            AlignSelf::SafeSelfEnd => AlignItems::SafeSelfEnd,
            AlignSelf::UnsafeCenter => AlignItems::UnsafeCenter,
            AlignSelf::UnsafeFlexStart => AlignItems::UnsafeFlexStart,
            AlignSelf::UnsafeFlexEnd => AlignItems::UnsafeFlexEnd,
            AlignSelf::UnsafeStart => AlignItems::UnsafeStart,
            AlignSelf::UnsafeEnd => AlignItems::UnsafeEnd,
            AlignSelf::UnsafeSelfStart => AlignItems::UnsafeSelfStart,
            AlignSelf::UnsafeSelfEnd => AlignItems::UnsafeSelfEnd,
        };

        let cross_start_far =
            axis_start_is_far(style.writing_mode, style.direction, !main_is_horizontal);
        let is_cross_reversed =
            (style.flex_wrap() == mango_css::values::FlexWrap::WrapReverse) ^ cross_start_far;
        let free_cross = cross_size - item_cross_size;
        let cross_start = if cross_start_far { free_cross } else { 0.0 };
        let cross_end = free_cross - cross_start;
        let self_start_far = axis_start_is_far(
            child_style.writing_mode,
            child_style.direction,
            !main_is_horizontal,
        );
        let self_start = if self_start_far { free_cross } else { 0.0 };
        let self_end = free_cross - self_start;
        let flex_start = if is_cross_reversed { free_cross } else { 0.0 };
        let flex_end = free_cross - flex_start;
        let cross_pos = match align {
            // `normal` and `stretch` behave as `flex-start` for out-of-flow boxes.
            AlignItems::Normal
            | AlignItems::Stretch
            | AlignItems::FlexStart
            | AlignItems::UnsafeFlexStart
            | AlignItems::SafeFlexStart => flex_start,
            AlignItems::FlexEnd | AlignItems::UnsafeFlexEnd | AlignItems::SafeFlexEnd => flex_end,
            AlignItems::Start
            | AlignItems::UnsafeStart
            | AlignItems::SafeStart
            | AlignItems::Baseline => cross_start,
            AlignItems::SelfStart | AlignItems::UnsafeSelfStart | AlignItems::SafeSelfStart => {
                self_start
            }
            AlignItems::End
            | AlignItems::UnsafeEnd
            | AlignItems::SafeEnd
            | AlignItems::LastBaseline => cross_end,
            AlignItems::SelfEnd | AlignItems::UnsafeSelfEnd | AlignItems::SafeSelfEnd => self_end,
            AlignItems::Center | AlignItems::UnsafeCenter => free_cross / 2.0,
            AlignItems::SafeCenter => (free_cross / 2.0).max(0.0),
        };

        let (h_offset, v_offset) = if main_is_horizontal {
            (main_pos, cross_pos)
        } else {
            (cross_pos, main_pos)
        };
        let x = container_x + h_offset + margin_l;
        let y = container_y + v_offset + margin_t;
        let (static_x, static_y) = (x, y);

        // Note: positioned.rs will add margin_l / margin_t to base_x / base_y when positioning
        child.dimensions.content.origin.x = static_x - margin_l;
        child.dimensions.content.origin.y = static_y - margin_t;
        child.static_position = Some(mango_core::Point::new(
            static_x - margin_l,
            static_y - margin_t,
        ));
    }
}
