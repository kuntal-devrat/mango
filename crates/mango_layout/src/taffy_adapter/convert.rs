use mango_css::computed::ComputedStyle;
use mango_css::values::{
    AlignContent as MangoAlignContent, AlignItems as MangoAlignItems, AlignSelf as MangoAlignSelf,
    BoxSizing as MangoBoxSizing, Direction as MangoDirection, Display as MangoDisplay,
    FlexDirection as MangoFlexDirection, FlexWrap as MangoFlexWrap,
    GridAutoFlow as MangoGridAutoFlow, GridPlacement as MangoGridPlacement,
    GridTrackSize as MangoGridTrackSize, JustifyContent as MangoJustifyContent,
    Length as MangoLength, Position as MangoPosition,
};
use taffy::geometry::{Line, Point, Rect, Size};
use taffy::prelude::*;
use taffy::style::{
    AlignContent, AlignItems, AlignItemsKeyword, AlignSelf, AlignmentSafety, BoxSizing, Dimension,
    Direction, Display, FlexDirection, FlexWrap, GridAutoFlow, GridPlacement,
    GridTemplateComponent, JustifyContent, LengthPercentage, LengthPercentageAuto,
    MaxTrackSizingFunction, MinTrackSizingFunction, Overflow, Position, Style, TrackSizingFunction,
};
use taffy::style_helpers::{auto, fr, length, line, minmax, percent, repeat, span, zero};

pub type CheapStr = String;

/// Converts a `mango_css::values::Length` to a Taffy `Dimension`.
pub fn to_taffy_dimension(
    len: &MangoLength,
    font_size: f32,
    root_font_size: f32,
    ref_dim: f32,
) -> Dimension {
    match len {
        MangoLength::Stretch => Dimension::stretch(),
        MangoLength::Auto => auto(),
        MangoLength::MinContent => Dimension::min_content(),
        MangoLength::MaxContent => Dimension::max_content(),
        MangoLength::FitContent => Dimension::fit_content(),
        MangoLength::Content => Dimension::content(),
        MangoLength::Percent(p) => {
            if ref_dim <= 0.0 {
                auto()
            } else {
                percent(p / 100.0)
            }
        }
        MangoLength::Px(px) => length(*px),
        _ => {
            let (_, vp_h) = mango_css::get_current_viewport();
            let px = len.to_px_with_viewport(font_size, root_font_size, ref_dim, vp_h);
            length(px)
        }
    }
}

/// Converts a `mango_css::values::Length` to a Taffy `LengthPercentageAuto`.
pub fn to_taffy_length_percentage_auto(
    len: &MangoLength,
    font_size: f32,
    root_font_size: f32,
    ref_dim: f32,
) -> LengthPercentageAuto {
    match len {
        MangoLength::Stretch => percent(1.0),
        MangoLength::Auto
        | MangoLength::MinContent
        | MangoLength::MaxContent
        | MangoLength::FitContent
        | MangoLength::Content => auto(),
        MangoLength::Percent(p) => {
            if ref_dim <= 0.0 {
                auto()
            } else {
                percent(p / 100.0)
            }
        }
        MangoLength::Px(px) => length(*px),
        _ => {
            let (_, vp_h) = mango_css::get_current_viewport();
            let px = len.to_px_with_viewport(font_size, root_font_size, ref_dim, vp_h);
            length(px)
        }
    }
}

/// Converts a `mango_css::values::Length` to a Taffy `LengthPercentage`.
pub fn to_taffy_length_percentage(
    len: &MangoLength,
    font_size: f32,
    root_font_size: f32,
    ref_dim: f32,
) -> LengthPercentage {
    match len {
        MangoLength::Stretch => percent(1.0),
        MangoLength::Auto => zero(),
        MangoLength::Percent(p) => {
            if ref_dim <= 0.0 {
                zero()
            } else {
                percent(p / 100.0)
            }
        }
        MangoLength::Px(px) => length(*px),
        _ => {
            let (_, vp_h) = mango_css::get_current_viewport();
            let px = len.to_px_with_viewport(font_size, root_font_size, ref_dim, vp_h);
            length(px)
        }
    }
}

/// Converts Mango `FlexDirection` to Taffy `FlexDirection`.
pub fn to_taffy_flex_direction(
    dir: MangoFlexDirection,
    wm: mango_css::values::WritingMode,
) -> FlexDirection {
    if wm.is_vertical() {
        let is_rl = matches!(
            wm,
            mango_css::values::WritingMode::VerticalRl | mango_css::values::WritingMode::SidewaysRl
        );
        match dir {
            MangoFlexDirection::Row => FlexDirection::Column,
            MangoFlexDirection::RowReverse => FlexDirection::ColumnReverse,
            MangoFlexDirection::Column => {
                if is_rl {
                    FlexDirection::RowReverse
                } else {
                    FlexDirection::Row
                }
            }
            MangoFlexDirection::ColumnReverse => {
                if is_rl {
                    FlexDirection::Row
                } else {
                    FlexDirection::RowReverse
                }
            }
        }
    } else {
        match dir {
            MangoFlexDirection::Row => FlexDirection::Row,
            MangoFlexDirection::RowReverse => FlexDirection::RowReverse,
            MangoFlexDirection::Column => FlexDirection::Column,
            MangoFlexDirection::ColumnReverse => FlexDirection::ColumnReverse,
        }
    }
}

/// Converts Mango `FlexWrap` to Taffy `FlexWrap`.
pub fn to_taffy_flex_wrap(wrap: MangoFlexWrap) -> FlexWrap {
    match wrap {
        MangoFlexWrap::NoWrap => FlexWrap::NoWrap,
        MangoFlexWrap::Wrap | MangoFlexWrap::Balance => FlexWrap::Wrap,
        MangoFlexWrap::WrapReverse | MangoFlexWrap::WrapReverseBalance => FlexWrap::WrapReverse,
    }
}

/// Converts Mango `JustifyContent` to Taffy `JustifyContent`.
pub fn to_taffy_justify_content(
    jc: MangoJustifyContent,
    is_grid: bool,
    flex_dir: mango_css::values::FlexDirection,
    dir: MangoDirection,
) -> JustifyContent {
    let is_reverse = !is_grid
        && matches!(
            flex_dir,
            mango_css::values::FlexDirection::RowReverse
                | mango_css::values::FlexDirection::ColumnReverse
        );
    let is_rtl = matches!(dir, MangoDirection::Rtl);
    let is_row = is_grid
        || matches!(
            flex_dir,
            mango_css::values::FlexDirection::Row | mango_css::values::FlexDirection::RowReverse
        );

    match jc {
        MangoJustifyContent::Normal => JustifyContent::NORMAL,
        MangoJustifyContent::FlexStart => {
            if is_grid {
                JustifyContent::START
            } else {
                JustifyContent::FLEX_START
            }
        }
        MangoJustifyContent::FlexEnd => {
            if is_grid {
                JustifyContent::END
            } else {
                JustifyContent::FLEX_END
            }
        }
        MangoJustifyContent::Start => {
            if is_grid {
                JustifyContent::START
            } else if is_reverse {
                JustifyContent::FLEX_END
            } else {
                JustifyContent::FLEX_START
            }
        }
        MangoJustifyContent::End => {
            if is_grid {
                JustifyContent::END
            } else if is_reverse {
                JustifyContent::FLEX_START
            } else {
                JustifyContent::FLEX_END
            }
        }
        MangoJustifyContent::Left => {
            if is_grid {
                if is_rtl {
                    JustifyContent::END
                } else {
                    JustifyContent::START
                }
            } else if is_row {
                if (!is_reverse && !is_rtl) || (is_reverse && is_rtl) {
                    JustifyContent::FLEX_START
                } else {
                    JustifyContent::FLEX_END
                }
            } else {
                JustifyContent::FLEX_START
            }
        }
        MangoJustifyContent::Right => {
            if is_grid {
                if is_rtl {
                    JustifyContent::START
                } else {
                    JustifyContent::END
                }
            } else if is_row {
                if (!is_reverse && !is_rtl) || (is_reverse && is_rtl) {
                    JustifyContent::FLEX_END
                } else {
                    JustifyContent::FLEX_START
                }
            } else {
                JustifyContent::FLEX_END
            }
        }
        MangoJustifyContent::Center => JustifyContent::CENTER,
        MangoJustifyContent::SpaceBetween => JustifyContent::SPACE_BETWEEN,
        MangoJustifyContent::SpaceAround => JustifyContent::SPACE_AROUND,
        MangoJustifyContent::SpaceEvenly => JustifyContent::SPACE_EVENLY,
    }
}

/// Converts Mango `AlignItems` to Taffy `AlignItems`, preserving `safe` / `unsafe` safety modifiers.
pub fn to_taffy_align_items(ai: MangoAlignItems) -> AlignItems {
    let make = |keyword, safety| AlignItems { keyword, safety };
    match ai {
        MangoAlignItems::Normal => AlignItems::NORMAL,
        MangoAlignItems::Stretch => AlignItems::STRETCH,
        MangoAlignItems::FlexStart => AlignItems::FLEX_START,
        MangoAlignItems::Start => AlignItems::START,
        MangoAlignItems::SelfStart => AlignItems::SELF_START,
        MangoAlignItems::FlexEnd => AlignItems::FLEX_END,
        MangoAlignItems::End => AlignItems::END,
        MangoAlignItems::SelfEnd => AlignItems::SELF_END,
        MangoAlignItems::Center => AlignItems::CENTER,
        MangoAlignItems::Baseline | MangoAlignItems::LastBaseline => AlignItems::BASELINE,
        MangoAlignItems::SafeFlexStart => AlignItems::SAFE_FLEX_START,
        MangoAlignItems::SafeStart => AlignItems::SAFE_START,
        MangoAlignItems::SafeSelfStart => AlignItems::SAFE_SELF_START,
        MangoAlignItems::SafeFlexEnd => AlignItems::SAFE_FLEX_END,
        MangoAlignItems::SafeEnd => AlignItems::SAFE_END,
        MangoAlignItems::SafeSelfEnd => AlignItems::SAFE_SELF_END,
        MangoAlignItems::SafeCenter => AlignItems::SAFE_CENTER,
        MangoAlignItems::UnsafeFlexStart => {
            make(AlignItemsKeyword::FlexStart, AlignmentSafety::Unsafe)
        }
        MangoAlignItems::UnsafeStart => make(AlignItemsKeyword::Start, AlignmentSafety::Unsafe),
        MangoAlignItems::UnsafeSelfStart => {
            make(AlignItemsKeyword::SelfStart, AlignmentSafety::Unsafe)
        }
        MangoAlignItems::UnsafeFlexEnd => make(AlignItemsKeyword::FlexEnd, AlignmentSafety::Unsafe),
        MangoAlignItems::UnsafeEnd => make(AlignItemsKeyword::End, AlignmentSafety::Unsafe),
        MangoAlignItems::UnsafeSelfEnd => make(AlignItemsKeyword::SelfEnd, AlignmentSafety::Unsafe),
        MangoAlignItems::UnsafeCenter => make(AlignItemsKeyword::Center, AlignmentSafety::Unsafe),
    }
}

/// Converts Mango `AlignSelf` to Taffy `Option<AlignSelf>`.
pub fn to_taffy_align_self(aself: MangoAlignSelf) -> Option<AlignSelf> {
    let make = |keyword, safety| Some(AlignSelf { keyword, safety });
    match aself {
        MangoAlignSelf::Auto => None,
        MangoAlignSelf::Normal => Some(AlignSelf::NORMAL),
        MangoAlignSelf::Stretch => Some(AlignSelf::STRETCH),
        MangoAlignSelf::FlexStart => Some(AlignSelf::FLEX_START),
        MangoAlignSelf::Start => Some(AlignSelf::START),
        MangoAlignSelf::SelfStart => Some(AlignSelf::SELF_START),
        MangoAlignSelf::FlexEnd => Some(AlignSelf::FLEX_END),
        MangoAlignSelf::End => Some(AlignSelf::END),
        MangoAlignSelf::SelfEnd => Some(AlignSelf::SELF_END),
        MangoAlignSelf::Center => Some(AlignSelf::CENTER),
        MangoAlignSelf::Baseline | MangoAlignSelf::LastBaseline => Some(AlignSelf::BASELINE),
        MangoAlignSelf::SafeFlexStart => Some(AlignSelf::SAFE_FLEX_START),
        MangoAlignSelf::SafeStart => Some(AlignSelf::SAFE_START),
        MangoAlignSelf::SafeSelfStart => Some(AlignSelf::SAFE_SELF_START),
        MangoAlignSelf::SafeFlexEnd => Some(AlignSelf::SAFE_FLEX_END),
        MangoAlignSelf::SafeEnd => Some(AlignSelf::SAFE_END),
        MangoAlignSelf::SafeSelfEnd => Some(AlignSelf::SAFE_SELF_END),
        MangoAlignSelf::SafeCenter => Some(AlignSelf::SAFE_CENTER),
        MangoAlignSelf::UnsafeFlexStart => {
            make(AlignItemsKeyword::FlexStart, AlignmentSafety::Unsafe)
        }
        MangoAlignSelf::UnsafeStart => make(AlignItemsKeyword::Start, AlignmentSafety::Unsafe),
        MangoAlignSelf::UnsafeSelfStart => {
            make(AlignItemsKeyword::SelfStart, AlignmentSafety::Unsafe)
        }
        MangoAlignSelf::UnsafeFlexEnd => make(AlignItemsKeyword::FlexEnd, AlignmentSafety::Unsafe),
        MangoAlignSelf::UnsafeEnd => make(AlignItemsKeyword::End, AlignmentSafety::Unsafe),
        MangoAlignSelf::UnsafeSelfEnd => make(AlignItemsKeyword::SelfEnd, AlignmentSafety::Unsafe),
        MangoAlignSelf::UnsafeCenter => make(AlignItemsKeyword::Center, AlignmentSafety::Unsafe),
    }
}

/// Converts Mango `JustifyItems` to Taffy `AlignItems`.
pub fn to_taffy_justify_items(
    ji: mango_css::values::JustifyItems,
    dir: MangoDirection,
) -> AlignItems {
    use mango_css::values::JustifyItems;
    let is_rtl = dir == MangoDirection::Rtl;
    let make = |keyword, safety| AlignItems { keyword, safety };
    let lr = |is_right: bool, safety| {
        let kw = if is_right ^ is_rtl {
            AlignItemsKeyword::End
        } else {
            AlignItemsKeyword::Start
        };
        make(kw, safety)
    };
    match ji {
        JustifyItems::Normal => AlignItems::NORMAL,
        JustifyItems::Stretch => AlignItems::STRETCH,
        JustifyItems::FlexStart => AlignItems::FLEX_START,
        JustifyItems::Start => AlignItems::START,
        JustifyItems::SelfStart => AlignItems::SELF_START,
        JustifyItems::FlexEnd => AlignItems::FLEX_END,
        JustifyItems::End => AlignItems::END,
        JustifyItems::SelfEnd => AlignItems::SELF_END,
        JustifyItems::Center => AlignItems::CENTER,
        JustifyItems::Baseline | JustifyItems::LastBaseline => AlignItems::BASELINE,
        JustifyItems::Left => lr(false, AlignmentSafety::Default),
        JustifyItems::Right => lr(true, AlignmentSafety::Default),
        JustifyItems::SafeLeft => lr(false, AlignmentSafety::Safe),
        JustifyItems::SafeRight => lr(true, AlignmentSafety::Safe),
        JustifyItems::UnsafeLeft => lr(false, AlignmentSafety::Unsafe),
        JustifyItems::UnsafeRight => lr(true, AlignmentSafety::Unsafe),
        JustifyItems::SafeCenter => AlignItems::SAFE_CENTER,
        JustifyItems::SafeFlexStart => AlignItems::SAFE_FLEX_START,
        JustifyItems::SafeFlexEnd => AlignItems::SAFE_FLEX_END,
        JustifyItems::SafeStart => AlignItems::SAFE_START,
        JustifyItems::SafeEnd => AlignItems::SAFE_END,
        JustifyItems::SafeSelfStart => AlignItems::SAFE_SELF_START,
        JustifyItems::SafeSelfEnd => AlignItems::SAFE_SELF_END,
        JustifyItems::UnsafeCenter => make(AlignItemsKeyword::Center, AlignmentSafety::Unsafe),
        JustifyItems::UnsafeFlexStart => {
            make(AlignItemsKeyword::FlexStart, AlignmentSafety::Unsafe)
        }
        JustifyItems::UnsafeFlexEnd => make(AlignItemsKeyword::FlexEnd, AlignmentSafety::Unsafe),
        JustifyItems::UnsafeStart => make(AlignItemsKeyword::Start, AlignmentSafety::Unsafe),
        JustifyItems::UnsafeEnd => make(AlignItemsKeyword::End, AlignmentSafety::Unsafe),
        JustifyItems::UnsafeSelfStart => {
            make(AlignItemsKeyword::SelfStart, AlignmentSafety::Unsafe)
        }
        JustifyItems::UnsafeSelfEnd => make(AlignItemsKeyword::SelfEnd, AlignmentSafety::Unsafe),
    }
}

/// Converts Mango `JustifySelf` to Taffy `Option<AlignSelf>`.
pub fn to_taffy_justify_self(
    js: mango_css::values::JustifySelf,
    dir: MangoDirection,
) -> Option<AlignSelf> {
    use mango_css::values::JustifySelf;
    let is_rtl = dir == MangoDirection::Rtl;
    let make = |keyword, safety| Some(AlignSelf { keyword, safety });
    let lr = |is_right: bool, safety| {
        let kw = if is_right ^ is_rtl {
            AlignItemsKeyword::End
        } else {
            AlignItemsKeyword::Start
        };
        make(kw, safety)
    };
    match js {
        JustifySelf::Auto => None,
        JustifySelf::Normal => Some(AlignSelf::NORMAL),
        JustifySelf::Stretch => Some(AlignSelf::STRETCH),
        JustifySelf::FlexStart => Some(AlignSelf::FLEX_START),
        JustifySelf::Start => Some(AlignSelf::START),
        JustifySelf::SelfStart => Some(AlignSelf::SELF_START),
        JustifySelf::FlexEnd => Some(AlignSelf::FLEX_END),
        JustifySelf::End => Some(AlignSelf::END),
        JustifySelf::SelfEnd => Some(AlignSelf::SELF_END),
        JustifySelf::Center => Some(AlignSelf::CENTER),
        JustifySelf::Baseline | JustifySelf::LastBaseline => Some(AlignSelf::BASELINE),
        JustifySelf::Left => lr(false, AlignmentSafety::Default),
        JustifySelf::Right => lr(true, AlignmentSafety::Default),
        JustifySelf::SafeLeft => lr(false, AlignmentSafety::Safe),
        JustifySelf::SafeRight => lr(true, AlignmentSafety::Safe),
        JustifySelf::UnsafeLeft => lr(false, AlignmentSafety::Unsafe),
        JustifySelf::UnsafeRight => lr(true, AlignmentSafety::Unsafe),
        JustifySelf::SafeCenter => Some(AlignSelf::SAFE_CENTER),
        JustifySelf::SafeFlexStart => Some(AlignSelf::SAFE_FLEX_START),
        JustifySelf::SafeFlexEnd => Some(AlignSelf::SAFE_FLEX_END),
        JustifySelf::SafeStart => Some(AlignSelf::SAFE_START),
        JustifySelf::SafeEnd => Some(AlignSelf::SAFE_END),
        JustifySelf::SafeSelfStart => Some(AlignSelf::SAFE_SELF_START),
        JustifySelf::SafeSelfEnd => Some(AlignSelf::SAFE_SELF_END),
        JustifySelf::UnsafeCenter => make(AlignItemsKeyword::Center, AlignmentSafety::Unsafe),
        JustifySelf::UnsafeFlexStart => make(AlignItemsKeyword::FlexStart, AlignmentSafety::Unsafe),
        JustifySelf::UnsafeFlexEnd => make(AlignItemsKeyword::FlexEnd, AlignmentSafety::Unsafe),
        JustifySelf::UnsafeStart => make(AlignItemsKeyword::Start, AlignmentSafety::Unsafe),
        JustifySelf::UnsafeEnd => make(AlignItemsKeyword::End, AlignmentSafety::Unsafe),
        JustifySelf::UnsafeSelfStart => make(AlignItemsKeyword::SelfStart, AlignmentSafety::Unsafe),
        JustifySelf::UnsafeSelfEnd => make(AlignItemsKeyword::SelfEnd, AlignmentSafety::Unsafe),
    }
}

/// Converts Mango `AlignContent` to Taffy `AlignContent`.
pub fn to_taffy_align_content(ac: MangoAlignContent) -> AlignContent {
    match ac {
        MangoAlignContent::Normal => AlignContent::NORMAL,
        MangoAlignContent::Stretch => AlignContent::STRETCH,
        MangoAlignContent::FlexStart => AlignContent::FLEX_START,
        MangoAlignContent::FlexEnd => AlignContent::FLEX_END,
        MangoAlignContent::Center => AlignContent::CENTER,
        MangoAlignContent::SpaceBetween => AlignContent::SPACE_BETWEEN,
        MangoAlignContent::SpaceAround => AlignContent::SPACE_AROUND,
        MangoAlignContent::SpaceEvenly => AlignContent::SPACE_EVENLY,
    }
}

/// Converts Mango `GridAutoFlow` to Taffy `GridAutoFlow`.
pub fn to_taffy_grid_auto_flow(flow: MangoGridAutoFlow) -> GridAutoFlow {
    match flow {
        MangoGridAutoFlow::Row => GridAutoFlow::Row,
        MangoGridAutoFlow::Column => GridAutoFlow::Column,
        MangoGridAutoFlow::RowDense => GridAutoFlow::RowDense,
        MangoGridAutoFlow::ColumnDense => GridAutoFlow::ColumnDense,
    }
}

/// Converts Mango `GridPlacement` to Taffy `GridPlacement`.
pub fn to_taffy_grid_placement(gp: &MangoGridPlacement) -> GridPlacement<CheapStr> {
    match gp {
        MangoGridPlacement::Auto => GridPlacement::Auto,
        MangoGridPlacement::Line(idx) => line(*idx as i16),
        MangoGridPlacement::Span(s) => span(*s),
        MangoGridPlacement::Area(name) => {
            GridPlacement::NamedLine(CheapStr::from(name.as_str()), 0)
        }
    }
}

fn is_pure_percent_calc(len: &MangoLength) -> Option<f32> {
    if let MangoLength::Calc(calc) = len
        && calc.em == 0.0
        && calc.ex == 0.0
        && calc.px == 0.0
        && calc.rem == 0.0
        && calc.vh == 0.0
        && calc.vw == 0.0
    {
        Some(calc.percent)
    } else {
        None
    }
}

fn convert_min_track(
    track: &MangoGridTrackSize,
    fs: f32,
    root_fs: f32,
    ref_dim: f32,
) -> MinTrackSizingFunction {
    match track {
        MangoGridTrackSize::Auto | MangoGridTrackSize::FitContent(_) => {
            MinTrackSizingFunction::AUTO
        }
        MangoGridTrackSize::MinContent => MinTrackSizingFunction::MIN_CONTENT,
        MangoGridTrackSize::MaxContent => MinTrackSizingFunction::MAX_CONTENT,
        MangoGridTrackSize::Length(MangoLength::Percent(p)) => {
            MinTrackSizingFunction::percent(p / 100.0)
        }
        MangoGridTrackSize::Length(MangoLength::Px(px)) => MinTrackSizingFunction::length(*px),
        MangoGridTrackSize::Length(other) => {
            if let Some(p) = is_pure_percent_calc(other) {
                return MinTrackSizingFunction::percent(p / 100.0);
            }
            let (_, vp_h) = mango_css::get_current_viewport();
            let px = other.to_px_with_viewport(fs, root_fs, ref_dim, vp_h);
            MinTrackSizingFunction::length(px)
        }
        _ => MinTrackSizingFunction::AUTO,
    }
}

fn convert_max_track(
    track: &MangoGridTrackSize,
    fs: f32,
    root_fs: f32,
    ref_dim: f32,
) -> MaxTrackSizingFunction {
    match track {
        MangoGridTrackSize::Auto => MaxTrackSizingFunction::AUTO,
        MangoGridTrackSize::MinContent => MaxTrackSizingFunction::MIN_CONTENT,
        MangoGridTrackSize::MaxContent => MaxTrackSizingFunction::MAX_CONTENT,
        MangoGridTrackSize::Fr(f) => fr(*f),
        MangoGridTrackSize::FitContent(len) => match len {
            MangoLength::Px(px) => MaxTrackSizingFunction::fit_content_px(*px),
            MangoLength::Percent(p) => MaxTrackSizingFunction::fit_content_percent(p / 100.0),
            other => {
                if let Some(p) = is_pure_percent_calc(other) {
                    MaxTrackSizingFunction::fit_content_percent(p / 100.0)
                } else {
                    let (_, vp_h) = mango_css::get_current_viewport();
                    let px = other.to_px_with_viewport(fs, root_fs, ref_dim, vp_h);
                    MaxTrackSizingFunction::fit_content_px(px)
                }
            }
        },
        MangoGridTrackSize::Length(MangoLength::Percent(p)) => {
            MaxTrackSizingFunction::percent(p / 100.0)
        }
        MangoGridTrackSize::Length(MangoLength::Px(px)) => MaxTrackSizingFunction::length(*px),
        MangoGridTrackSize::Length(other) => {
            if let Some(p) = is_pure_percent_calc(other) {
                return MaxTrackSizingFunction::percent(p / 100.0);
            }
            let (_, vp_h) = mango_css::get_current_viewport();
            let px = other.to_px_with_viewport(fs, root_fs, ref_dim, vp_h);
            MaxTrackSizingFunction::length(px)
        }
        _ => MaxTrackSizingFunction::AUTO,
    }
}

/// Converts Mango `grid-template-areas` rows into Taffy `GridTemplateAreas`.
pub fn to_taffy_grid_template_areas(
    areas: &[Vec<String>],
) -> Option<taffy::style::GridTemplateAreas<CheapStr>> {
    if areas.is_empty() {
        return None;
    }
    let row_count = areas.len() as u16;
    let column_count = areas.iter().map(|r| r.len()).max().unwrap_or(0) as u16;
    if row_count == 0 || column_count == 0 {
        return None;
    }
    let mut bounds: std::collections::HashMap<&str, (usize, usize, usize, usize, usize)> =
        std::collections::HashMap::new();
    for (r, row) in areas.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            if cell == "." || cell.is_empty() {
                continue;
            }
            bounds
                .entry(cell.as_str())
                .and_modify(|(r0, r1, c0, c1, cnt)| {
                    *r0 = (*r0).min(r);
                    *r1 = (*r1).max(r);
                    *c0 = (*c0).min(c);
                    *c1 = (*c1).max(c);
                    *cnt += 1;
                })
                .or_insert((r, r, c, c, 1));
        }
    }
    let mut result = Vec::with_capacity(bounds.len());
    for (name, (r0, r1, c0, c1, cnt)) in bounds {
        if cnt == (r1 - r0 + 1) * (c1 - c0 + 1) {
            result.push(taffy::style::GridTemplateArea {
                name: CheapStr::from(name),
                row_start: (r0 + 1) as u16,
                row_end: (r1 + 2) as u16,
                column_start: (c0 + 1) as u16,
                column_end: (c1 + 2) as u16,
            });
        }
    }
    Some(taffy::style::GridTemplateAreas {
        areas: result,
        row_count,
        column_count,
    })
}

/// Converts Mango named grid lines `(name, 0-based track boundary index)` into Taffy's per-line vectors.
pub fn to_taffy_grid_line_names(
    lines: &[(String, usize)],
    track_count: usize,
) -> Vec<Vec<CheapStr>> {
    if lines.is_empty() {
        return Vec::new();
    }
    let max_idx = lines.iter().map(|(_, idx)| *idx).max().unwrap_or(0);
    let len = (track_count + 1).max(max_idx + 1);
    let mut out = vec![Vec::new(); len];
    for (name, idx) in lines {
        if let Some(bucket) = out.get_mut(*idx) {
            bucket.push(CheapStr::from(name.as_str()));
        }
    }
    out
}

/// Converts a single Mango `GridTrackSize` to a Taffy `TrackSizingFunction`.
pub fn to_taffy_track_sizing_function(
    track: &MangoGridTrackSize,
    fs: f32,
    root_fs: f32,
    ref_dim: f32,
) -> TrackSizingFunction {
    match track {
        MangoGridTrackSize::MinMax(min_t, max_t) => {
            let min_fn = convert_min_track(min_t, fs, root_fs, ref_dim);
            let max_fn = convert_max_track(max_t, fs, root_fs, ref_dim);
            minmax(min_fn, max_fn)
        }
        _ => {
            let min_fn = convert_min_track(track, fs, root_fs, ref_dim);
            let max_fn = convert_max_track(track, fs, root_fs, ref_dim);
            minmax(min_fn, max_fn)
        }
    }
}

/// Converts a list of Mango grid track templates to Taffy track template components.
pub fn to_taffy_grid_template(
    tracks: &[MangoGridTrackSize],
    fs: f32,
    root_fs: f32,
    ref_dim: f32,
) -> Vec<GridTemplateComponent<CheapStr>> {
    let mut out = Vec::with_capacity(tracks.len());
    for t in tracks {
        match t {
            MangoGridTrackSize::RepeatAutoFit(inner) => {
                let track_fn = to_taffy_track_sizing_function(inner, fs, root_fs, ref_dim);
                if matches!(**inner, MangoGridTrackSize::Fr(_)) {
                    out.push(GridTemplateComponent::Single(track_fn));
                } else {
                    out.push(repeat(
                        taffy::style::RepetitionCount::AutoFit,
                        vec![track_fn],
                    ));
                }
            }
            MangoGridTrackSize::RepeatAutoFill(inner) => {
                let track_fn = to_taffy_track_sizing_function(inner, fs, root_fs, ref_dim);
                if matches!(**inner, MangoGridTrackSize::Fr(_)) {
                    out.push(GridTemplateComponent::Single(track_fn));
                } else {
                    out.push(repeat(
                        taffy::style::RepetitionCount::AutoFill,
                        vec![track_fn],
                    ));
                }
            }
            other => {
                let track_fn = to_taffy_track_sizing_function(other, fs, root_fs, ref_dim);
                out.push(GridTemplateComponent::Single(track_fn));
            }
        }
    }
    out
}

/// Converts a list of Mango grid auto track sizes to Taffy track sizing functions.
pub fn to_taffy_grid_auto_tracks(
    tracks: &[MangoGridTrackSize],
    fs: f32,
    root_fs: f32,
    ref_dim: f32,
) -> Vec<TrackSizingFunction> {
    if tracks.is_empty() {
        vec![auto()]
    } else {
        tracks
            .iter()
            .map(|t| to_taffy_track_sizing_function(t, fs, root_fs, ref_dim))
            .collect()
    }
}

/// Maps a `ComputedStyle` to a `taffy::style::Style`.
pub fn to_taffy_style(style: &ComputedStyle, cb_w: f32, cb_h: f32) -> Style<CheapStr> {
    let fs = style.font_size;
    let root_fs = style.root_font_size;

    let display = match style.display {
        MangoDisplay::Flex | MangoDisplay::InlineFlex => Display::Flex,
        MangoDisplay::Grid | MangoDisplay::InlineGrid => Display::Grid,
        MangoDisplay::None => Display::None,
        _ => Display::Block,
    };

    let box_sizing = match style.box_sizing {
        MangoBoxSizing::BorderBox => BoxSizing::BorderBox,
        MangoBoxSizing::ContentBox => BoxSizing::ContentBox,
    };

    let position = match style.position {
        MangoPosition::Absolute => Position::Absolute,
        MangoPosition::Fixed => Position::Fixed,
        MangoPosition::Relative => Position::Relative,
        MangoPosition::Sticky => Position::Sticky,
        MangoPosition::Static => Position::Static,
    };

    let size = Size {
        width: to_taffy_dimension(&style.width, fs, root_fs, cb_w),
        height: to_taffy_dimension(&style.height, fs, root_fs, cb_h),
    };

    let has_overflow_x_clipping = matches!(
        style.overflow_x,
        mango_css::values::Overflow::Hidden
            | mango_css::values::Overflow::Scroll
            | mango_css::values::Overflow::Auto
    );
    let has_overflow_y_clipping = matches!(
        style.overflow_y,
        mango_css::values::Overflow::Hidden
            | mango_css::values::Overflow::Scroll
            | mango_css::values::Overflow::Auto
    );
    let has_clipping = has_overflow_x_clipping || has_overflow_y_clipping;

    let min_width = if style.min_width == MangoLength::Auto && has_clipping {
        zero()
    } else {
        to_taffy_length_percentage_auto(&style.min_width, fs, root_fs, cb_w)
    };

    let min_height = if style.min_height == MangoLength::Auto && has_clipping {
        zero()
    } else {
        to_taffy_length_percentage_auto(&style.min_height, fs, root_fs, cb_h)
    };

    let min_size = Size {
        width: min_width,
        height: min_height,
    };

    let mut max_size = Size {
        width: to_taffy_length_percentage_auto(&style.max_width, fs, root_fs, cb_w),
        height: to_taffy_length_percentage_auto(&style.max_height, fs, root_fs, cb_h),
    };
    if min_size.width.into_raw().tag() == taffy::style::CompactLength::LENGTH_TAG
        && max_size.width.into_raw().tag() == taffy::style::CompactLength::LENGTH_TAG
        && max_size.width.into_raw().value() < min_size.width.into_raw().value()
    {
        max_size.width = length(min_size.width.into_raw().value());
    }
    if min_size.height.into_raw().tag() == taffy::style::CompactLength::LENGTH_TAG
        && max_size.height.into_raw().tag() == taffy::style::CompactLength::LENGTH_TAG
        && max_size.height.into_raw().value() < min_size.height.into_raw().value()
    {
        max_size.height = length(min_size.height.into_raw().value());
    }

    // CSS 2.1 §8.3 / §8.4: vertical margin & padding percentages resolve against containing block width.
    let margin = Rect {
        top: to_taffy_length_percentage_auto(&style.margin_top, fs, root_fs, cb_w),
        right: to_taffy_length_percentage_auto(&style.margin_right, fs, root_fs, cb_w),
        bottom: to_taffy_length_percentage_auto(&style.margin_bottom, fs, root_fs, cb_w),
        left: to_taffy_length_percentage_auto(&style.margin_left, fs, root_fs, cb_w),
    };

    let padding = Rect {
        top: to_taffy_length_percentage(&style.padding_top, fs, root_fs, cb_w),
        right: to_taffy_length_percentage(&style.padding_right, fs, root_fs, cb_w),
        bottom: to_taffy_length_percentage(&style.padding_bottom, fs, root_fs, cb_w),
        left: to_taffy_length_percentage(&style.padding_left, fs, root_fs, cb_w),
    };

    let border = Rect {
        top: length(style.border_top_width),
        right: length(style.border_right_width),
        bottom: length(style.border_bottom_width),
        left: length(style.border_left_width),
    };

    let gap = Size {
        width: to_taffy_length_percentage(&style.column_gap(), fs, root_fs, cb_w),
        height: to_taffy_length_percentage(&style.row_gap(), fs, root_fs, cb_h),
    };

    let flex_direction = to_taffy_flex_direction(style.flex_direction(), style.writing_mode);
    let flex_wrap = to_taffy_flex_wrap(style.flex_wrap());
    let flex_basis = to_taffy_dimension(&style.flex_basis(), fs, root_fs, cb_w);
    let flex_grow = style.flex_grow().max(0.0);
    let flex_shrink = style.flex_shrink().max(0.0);

    let is_grid = display == Display::Grid;
    let justify_content = to_taffy_justify_content(
        style.justify_content(),
        is_grid,
        style.flex_direction(),
        style.direction,
    );
    let align_items = to_taffy_align_items(style.align_items());
    let align_self = to_taffy_align_self(style.align_self());
    let justify_items = to_taffy_justify_items(style.justify_items(), style.direction);
    let justify_self = to_taffy_justify_self(style.justify_self(), style.direction);
    let align_content = to_taffy_align_content(style.align_content());

    let (
        grid_template_columns,
        grid_template_rows,
        grid_auto_columns,
        grid_auto_rows,
        grid_template_areas,
        grid_template_column_names,
        grid_template_row_names,
    ) = if is_grid {
        (
            to_taffy_grid_template(style.grid_template_columns(), fs, root_fs, cb_w),
            to_taffy_grid_template(style.grid_template_rows(), fs, root_fs, cb_h),
            to_taffy_grid_auto_tracks(style.grid_auto_columns(), fs, root_fs, cb_w),
            to_taffy_grid_auto_tracks(style.grid_auto_rows(), fs, root_fs, cb_h),
            to_taffy_grid_template_areas(style.grid_template_areas()),
            to_taffy_grid_line_names(
                style.grid_column_lines(),
                style.grid_template_columns().len(),
            ),
            to_taffy_grid_line_names(style.grid_row_lines(), style.grid_template_rows().len()),
        )
    } else {
        (
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
            Vec::new(),
            Vec::new(),
        )
    };
    let grid_auto_flow = to_taffy_grid_auto_flow(style.grid_auto_flow());

    let grid_column = Line {
        start: to_taffy_grid_placement(style.grid_column_start()),
        end: to_taffy_grid_placement(style.grid_column_end()),
    };
    let grid_row = Line {
        start: to_taffy_grid_placement(style.grid_row_start()),
        end: to_taffy_grid_placement(style.grid_row_end()),
    };

    let direction = match style.direction {
        MangoDirection::Rtl => Direction::Rtl,
        _ => Direction::Ltr,
    };

    let overflow_x = match style.overflow_x {
        mango_css::values::Overflow::Scroll => Overflow::Scroll,
        mango_css::values::Overflow::Hidden => Overflow::Hidden,
        _ => Overflow::Visible,
    };
    let overflow_y = match style.overflow_y {
        mango_css::values::Overflow::Scroll => Overflow::Scroll,
        mango_css::values::Overflow::Hidden => Overflow::Hidden,
        _ => Overflow::Visible,
    };

    Style {
        display,
        box_sizing,
        position,
        direction,
        size,
        min_size,
        max_size,
        aspect_ratio: style.aspect_ratio().filter(|&r| r > 0.0),
        margin,
        padding,
        border,
        gap,
        flex_direction,
        flex_wrap,
        flex_basis,
        flex_grow,
        flex_shrink,
        justify_content,
        align_items,
        align_self,
        justify_items,
        justify_self,
        align_content,
        grid_template_columns,
        grid_template_rows,
        grid_auto_columns,
        grid_auto_rows,
        grid_template_areas,
        grid_template_column_names,
        grid_template_row_names,
        grid_auto_flow,
        grid_column,
        grid_row,
        overflow: Point {
            x: overflow_x,
            y: overflow_y,
        },
        scrollbar_width: 6.0,
        ..Default::default()
    }
}
