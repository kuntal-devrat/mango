//! Flexbox and Grid property compute and application.

use crate::computed::style::ComputedStyle;
use crate::values::{
    AlignContent, AlignItems, AlignSelf, FlexDirection, FlexWrap, GridAutoFlow, GridPlacement,
    GridTrackSize, JustifyContent, JustifyItems, JustifySelf, Length, TextAlign, Value,
};

pub(crate) fn value_to_track_size(v: &Value) -> Option<GridTrackSize> {
    match v {
        Value::Length(l) => Some(GridTrackSize::Length(*l)),
        Value::Fr(f) => Some(GridTrackSize::Fr(*f)),
        Value::GridTrackList(list) if list.len() == 1 => Some(list[0].clone()),
        Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
            "auto" => Some(GridTrackSize::Auto),
            "min-content" => Some(GridTrackSize::MinContent),
            "max-content" => Some(GridTrackSize::MaxContent),
            "subgrid" => Some(GridTrackSize::Subgrid),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn value_to_track_list(v: &Value) -> Vec<GridTrackSize> {
    match v {
        Value::GridTrackList(list) => list.clone(),
        Value::GridTrackListWithLines { tracks, .. } => tracks.clone(),
        Value::List(items) => items.iter().filter_map(value_to_track_size).collect(),
        single => value_to_track_size(single).into_iter().collect(),
    }
}

pub(crate) fn value_to_template_areas(v: &Value) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    match v {
        Value::List(items) => {
            for item in items {
                if let Value::String(s) = item {
                    let cells: Vec<String> = s
                        .split_whitespace()
                        .map(|w| w.to_ascii_lowercase())
                        .collect();
                    if !cells.is_empty() {
                        rows.push(cells);
                    }
                }
            }
        }
        Value::String(s) => {
            for line in s.lines() {
                let cells: Vec<String> = line
                    .split_whitespace()
                    .map(|w| w.to_ascii_lowercase())
                    .collect();
                if !cells.is_empty() {
                    rows.push(cells);
                }
            }
        }
        _ => {}
    }
    rows
}

pub(crate) fn value_to_placement(v: &Value) -> GridPlacement {
    match v {
        Value::GridPlacement(gp) => gp.clone(),
        Value::Number(n) => GridPlacement::Line(*n as i32),
        Value::Keyword(k) if k.eq_ignore_ascii_case("auto") => GridPlacement::Auto,
        Value::Keyword(k) => GridPlacement::Area(k.to_ascii_lowercase()),
        Value::String(s) => GridPlacement::Area(s.to_ascii_lowercase()),
        _ => GridPlacement::Auto,
    }
}

fn list_to_str(list: &[Value]) -> String {
    let parts: Vec<&str> = list
        .iter()
        .filter_map(|v| match v {
            Value::Keyword(k) => Some(k.as_str()),
            Value::AlignItems(ai) => Some(ai.as_str()),
            Value::AlignSelf(as_val) => Some(as_val.as_str()),
            Value::JustifyItems(ji) => Some(ji.as_str()),
            Value::JustifySelf(js) => Some(js.as_str()),
            Value::JustifyContent(jc) => Some(match jc {
                JustifyContent::Normal => "normal",
                JustifyContent::FlexStart => "flex-start",
                JustifyContent::FlexEnd => "flex-end",
                JustifyContent::Center => "center",
                JustifyContent::SpaceBetween => "space-between",
                JustifyContent::SpaceAround => "space-around",
                JustifyContent::SpaceEvenly => "space-evenly",
                JustifyContent::Start => "start",
                JustifyContent::End => "end",
                JustifyContent::Left => "left",
                JustifyContent::Right => "right",
            }),
            Value::TextAlign(ta) => Some(match ta {
                TextAlign::Start => "start",
                TextAlign::End => "end",
                TextAlign::Left => "left",
                TextAlign::Right => "right",
                TextAlign::Center => "center",
                TextAlign::Justify => "justify",
            }),
            Value::Float(f) => match f {
                crate::values::Float::Left => Some("left"),
                crate::values::Float::Right => Some("right"),
                _ => None,
            },
            _ => None,
        })
        .collect();
    parts.join(" ").to_ascii_lowercase()
}

fn parse_align_items_str(s: &str) -> Option<AlignItems> {
    match s.trim().to_ascii_lowercase().as_str() {
        "normal" => Some(AlignItems::Normal),
        "stretch" => Some(AlignItems::Stretch),
        "flex-start" | "flow-start" => Some(AlignItems::FlexStart),
        "flex-end" | "flow-end" => Some(AlignItems::FlexEnd),
        "start" => Some(AlignItems::Start),
        "end" => Some(AlignItems::End),
        "center" => Some(AlignItems::Center),
        "baseline" | "first baseline" => Some(AlignItems::Baseline),
        "last baseline" => Some(AlignItems::LastBaseline),
        "self-start" => Some(AlignItems::SelfStart),
        "self-end" => Some(AlignItems::SelfEnd),
        "safe center" => Some(AlignItems::SafeCenter),
        "safe flex-start" | "safe flow-start" => Some(AlignItems::SafeFlexStart),
        "safe flex-end" | "safe flow-end" => Some(AlignItems::SafeFlexEnd),
        "safe start" => Some(AlignItems::SafeStart),
        "safe end" => Some(AlignItems::SafeEnd),
        "safe self-start" => Some(AlignItems::SafeSelfStart),
        "safe self-end" => Some(AlignItems::SafeSelfEnd),
        "unsafe center" => Some(AlignItems::UnsafeCenter),
        "unsafe flex-start" | "unsafe flow-start" => Some(AlignItems::UnsafeFlexStart),
        "unsafe flex-end" | "unsafe flow-end" => Some(AlignItems::UnsafeFlexEnd),
        "unsafe start" => Some(AlignItems::UnsafeStart),
        "unsafe end" => Some(AlignItems::UnsafeEnd),
        "unsafe self-start" => Some(AlignItems::UnsafeSelfStart),
        "unsafe self-end" => Some(AlignItems::UnsafeSelfEnd),
        _ => None,
    }
}

fn parse_align_self_str(s: &str) -> Option<AlignSelf> {
    match s.trim().to_ascii_lowercase().as_str() {
        "auto" => Some(AlignSelf::Auto),
        "normal" => Some(AlignSelf::Normal),
        "stretch" => Some(AlignSelf::Stretch),
        "flex-start" | "flow-start" => Some(AlignSelf::FlexStart),
        "flex-end" | "flow-end" => Some(AlignSelf::FlexEnd),
        "start" => Some(AlignSelf::Start),
        "end" => Some(AlignSelf::End),
        "center" => Some(AlignSelf::Center),
        "baseline" | "first baseline" => Some(AlignSelf::Baseline),
        "last baseline" => Some(AlignSelf::LastBaseline),
        "self-start" => Some(AlignSelf::SelfStart),
        "self-end" => Some(AlignSelf::SelfEnd),
        "safe center" => Some(AlignSelf::SafeCenter),
        "safe flex-start" | "safe flow-start" => Some(AlignSelf::SafeFlexStart),
        "safe flex-end" | "safe flow-end" => Some(AlignSelf::SafeFlexEnd),
        "safe start" => Some(AlignSelf::SafeStart),
        "safe end" => Some(AlignSelf::SafeEnd),
        "safe self-start" => Some(AlignSelf::SafeSelfStart),
        "safe self-end" => Some(AlignSelf::SafeSelfEnd),
        "unsafe center" => Some(AlignSelf::UnsafeCenter),
        "unsafe flex-start" | "unsafe flow-start" => Some(AlignSelf::UnsafeFlexStart),
        "unsafe flex-end" | "unsafe flow-end" => Some(AlignSelf::UnsafeFlexEnd),
        "unsafe start" => Some(AlignSelf::UnsafeStart),
        "unsafe end" => Some(AlignSelf::UnsafeEnd),
        "unsafe self-start" => Some(AlignSelf::UnsafeSelfStart),
        "unsafe self-end" => Some(AlignSelf::UnsafeSelfEnd),
        _ => None,
    }
}

fn parse_justify_items_str(s: &str) -> Option<JustifyItems> {
    match s.trim().to_ascii_lowercase().as_str() {
        "normal" => Some(JustifyItems::Normal),
        "stretch" => Some(JustifyItems::Stretch),
        "flex-start" | "flow-start" => Some(JustifyItems::FlexStart),
        "flex-end" | "flow-end" => Some(JustifyItems::FlexEnd),
        "start" => Some(JustifyItems::Start),
        "end" => Some(JustifyItems::End),
        "center" => Some(JustifyItems::Center),
        "baseline" | "first baseline" => Some(JustifyItems::Baseline),
        "last baseline" => Some(JustifyItems::LastBaseline),
        "self-start" => Some(JustifyItems::SelfStart),
        "self-end" => Some(JustifyItems::SelfEnd),
        "left" => Some(JustifyItems::Left),
        "right" => Some(JustifyItems::Right),
        "safe center" => Some(JustifyItems::SafeCenter),
        "safe flex-start" | "safe flow-start" => Some(JustifyItems::SafeFlexStart),
        "safe flex-end" | "safe flow-end" => Some(JustifyItems::SafeFlexEnd),
        "safe start" => Some(JustifyItems::SafeStart),
        "safe end" => Some(JustifyItems::SafeEnd),
        "safe self-start" => Some(JustifyItems::SafeSelfStart),
        "safe self-end" => Some(JustifyItems::SafeSelfEnd),
        "safe left" => Some(JustifyItems::SafeLeft),
        "safe right" => Some(JustifyItems::SafeRight),
        "unsafe center" => Some(JustifyItems::UnsafeCenter),
        "unsafe flex-start" | "unsafe flow-start" => Some(JustifyItems::UnsafeFlexStart),
        "unsafe flex-end" | "unsafe flow-end" => Some(JustifyItems::UnsafeFlexEnd),
        "unsafe start" => Some(JustifyItems::UnsafeStart),
        "unsafe end" => Some(JustifyItems::UnsafeEnd),
        "unsafe self-start" => Some(JustifyItems::UnsafeSelfStart),
        "unsafe self-end" => Some(JustifyItems::UnsafeSelfEnd),
        "unsafe left" => Some(JustifyItems::UnsafeLeft),
        "unsafe right" => Some(JustifyItems::UnsafeRight),
        _ => None,
    }
}

fn parse_justify_self_str(s: &str) -> Option<JustifySelf> {
    match s.trim().to_ascii_lowercase().as_str() {
        "auto" => Some(JustifySelf::Auto),
        "normal" => Some(JustifySelf::Normal),
        "stretch" => Some(JustifySelf::Stretch),
        "flex-start" | "flow-start" => Some(JustifySelf::FlexStart),
        "flex-end" | "flow-end" => Some(JustifySelf::FlexEnd),
        "start" => Some(JustifySelf::Start),
        "end" => Some(JustifySelf::End),
        "center" => Some(JustifySelf::Center),
        "baseline" | "first baseline" => Some(JustifySelf::Baseline),
        "last baseline" => Some(JustifySelf::LastBaseline),
        "self-start" => Some(JustifySelf::SelfStart),
        "self-end" => Some(JustifySelf::SelfEnd),
        "left" => Some(JustifySelf::Left),
        "right" => Some(JustifySelf::Right),
        "safe center" => Some(JustifySelf::SafeCenter),
        "safe flex-start" | "safe flow-start" => Some(JustifySelf::SafeFlexStart),
        "safe flex-end" | "safe flow-end" => Some(JustifySelf::SafeFlexEnd),
        "safe start" => Some(JustifySelf::SafeStart),
        "safe end" => Some(JustifySelf::SafeEnd),
        "safe self-start" => Some(JustifySelf::SafeSelfStart),
        "safe self-end" => Some(JustifySelf::SafeSelfEnd),
        "safe left" => Some(JustifySelf::SafeLeft),
        "safe right" => Some(JustifySelf::SafeRight),
        "unsafe center" => Some(JustifySelf::UnsafeCenter),
        "unsafe flex-start" | "unsafe flow-start" => Some(JustifySelf::UnsafeFlexStart),
        "unsafe flex-end" | "unsafe flow-end" => Some(JustifySelf::UnsafeFlexEnd),
        "unsafe start" => Some(JustifySelf::UnsafeStart),
        "unsafe end" => Some(JustifySelf::UnsafeEnd),
        "unsafe self-start" => Some(JustifySelf::UnsafeSelfStart),
        "unsafe self-end" => Some(JustifySelf::UnsafeSelfEnd),
        "unsafe left" => Some(JustifySelf::UnsafeLeft),
        "unsafe right" => Some(JustifySelf::UnsafeRight),
        _ => None,
    }
}

/// Applies flexbox and CSS grid properties to a ComputedStyle.
pub(crate) fn apply_grid_flex_property(style: &mut ComputedStyle, prop: &str, val: &Value) -> bool {
    match prop {
        "flex-direction" => match val {
            Value::FlexDirection(fd) => style.rare_flex_mut().flex_direction = *fd,
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "row" => style.rare_flex_mut().flex_direction = FlexDirection::Row,
                "row-reverse" => style.rare_flex_mut().flex_direction = FlexDirection::RowReverse,
                "column" => style.rare_flex_mut().flex_direction = FlexDirection::Column,
                "column-reverse" => {
                    style.rare_flex_mut().flex_direction = FlexDirection::ColumnReverse
                }
                _ => {}
            },
            _ => {}
        },
        "flex-wrap" => match val {
            Value::FlexWrap(fw) => style.rare_flex_mut().flex_wrap = *fw,
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "nowrap" => style.rare_flex_mut().flex_wrap = FlexWrap::NoWrap,
                "wrap" => style.rare_flex_mut().flex_wrap = FlexWrap::Wrap,
                "wrap-reverse" => style.rare_flex_mut().flex_wrap = FlexWrap::WrapReverse,
                "balance" => style.rare_flex_mut().flex_wrap = FlexWrap::Balance,
                "wrap-reverse balance" => {
                    style.rare_flex_mut().flex_wrap = FlexWrap::WrapReverseBalance
                }
                _ => {}
            },
            _ => {}
        },
        "flex-line-count" => match val {
            Value::Number(n) => {
                let count = n.round() as i64;
                if count >= 1 {
                    style.rare_flex_mut().flex_line_count = Some(count as u32);
                }
            }
            Value::Length(len) => {
                let px = len.to_px(style.font_size, style.root_font_size, 0.0);
                if px.is_nan() {
                    style.rare_flex_mut().flex_line_count = Some(1);
                } else {
                    let count = px.round() as i64;
                    if count >= 1 {
                        style.rare_flex_mut().flex_line_count = Some(count as u32);
                    }
                }
            }
            _ => {}
        },
        "justify-content" => match val {
            Value::JustifyContent(jc) => style.rare_flex_mut().justify_content = *jc,
            Value::TextAlign(TextAlign::Center) => {
                style.rare_flex_mut().justify_content = JustifyContent::Center
            }
            Value::Keyword(kw) => match kw.to_ascii_lowercase().as_str() {
                "normal" => style.rare_flex_mut().justify_content = JustifyContent::Normal,
                "center" => style.rare_flex_mut().justify_content = JustifyContent::Center,
                "flex-start" | "flow-start" => {
                    style.rare_flex_mut().justify_content = JustifyContent::FlexStart
                }
                "flex-end" | "flow-end" => {
                    style.rare_flex_mut().justify_content = JustifyContent::FlexEnd
                }
                "start" => style.rare_flex_mut().justify_content = JustifyContent::Start,
                "end" => style.rare_flex_mut().justify_content = JustifyContent::End,
                "left" => style.rare_flex_mut().justify_content = JustifyContent::Left,
                "right" => style.rare_flex_mut().justify_content = JustifyContent::Right,
                "space-between" => {
                    style.rare_flex_mut().justify_content = JustifyContent::SpaceBetween
                }
                "space-around" => {
                    style.rare_flex_mut().justify_content = JustifyContent::SpaceAround
                }
                "space-evenly" => {
                    style.rare_flex_mut().justify_content = JustifyContent::SpaceEvenly
                }
                _ => {}
            },
            _ => {}
        },
        "justify-items" => match val {
            Value::JustifyItems(ji) => style.rare_flex_mut().justify_items = *ji,
            Value::AlignItems(ai) => {
                style.rare_flex_mut().justify_items = match ai {
                    AlignItems::Stretch => JustifyItems::Stretch,
                    AlignItems::FlexStart => JustifyItems::FlexStart,
                    AlignItems::FlexEnd => JustifyItems::FlexEnd,
                    AlignItems::Center => JustifyItems::Center,
                    AlignItems::Baseline | AlignItems::LastBaseline => JustifyItems::Baseline,
                    _ => JustifyItems::Stretch,
                };
            }
            Value::TextAlign(TextAlign::Center) => {
                style.rare_flex_mut().justify_items = JustifyItems::Center
            }
            Value::JustifyContent(jc) => {
                style.rare_flex_mut().justify_items = match jc {
                    JustifyContent::Normal => JustifyItems::Normal,
                    JustifyContent::FlexStart => JustifyItems::FlexStart,
                    JustifyContent::FlexEnd => JustifyItems::FlexEnd,
                    JustifyContent::Start => JustifyItems::Start,
                    JustifyContent::End => JustifyItems::End,
                    JustifyContent::Left => JustifyItems::Left,
                    JustifyContent::Right => JustifyItems::Right,
                    JustifyContent::Center => JustifyItems::Center,
                    _ => JustifyItems::Normal,
                };
            }
            Value::Keyword(kw) => {
                if let Some(ji) = parse_justify_items_str(kw) {
                    style.rare_flex_mut().justify_items = ji;
                }
            }
            Value::Float(f) => {
                if *f == crate::values::Float::Left {
                    style.rare_flex_mut().justify_items = JustifyItems::Left;
                } else if *f == crate::values::Float::Right {
                    style.rare_flex_mut().justify_items = JustifyItems::Right;
                }
            }
            Value::List(list) => {
                let s = list_to_str(list);
                if let Some(ji) = parse_justify_items_str(&s) {
                    style.rare_flex_mut().justify_items = ji;
                }
            }
            _ => {}
        },
        "justify-self" => match val {
            Value::JustifySelf(js) => style.rare_flex_mut().justify_self = *js,
            Value::Float(f) => {
                if *f == crate::values::Float::Left {
                    style.rare_flex_mut().justify_self = JustifySelf::Left;
                } else if *f == crate::values::Float::Right {
                    style.rare_flex_mut().justify_self = JustifySelf::Right;
                }
            }
            Value::AlignItems(ai) => {
                style.rare_flex_mut().justify_self = match ai {
                    AlignItems::Stretch => JustifySelf::Stretch,
                    AlignItems::FlexStart => JustifySelf::FlexStart,
                    AlignItems::FlexEnd => JustifySelf::FlexEnd,
                    AlignItems::Start => JustifySelf::Start,
                    AlignItems::End => JustifySelf::End,
                    AlignItems::Center => JustifySelf::Center,
                    AlignItems::Baseline | AlignItems::LastBaseline => JustifySelf::Baseline,
                    AlignItems::SelfStart => JustifySelf::SelfStart,
                    AlignItems::SelfEnd => JustifySelf::SelfEnd,
                    _ => JustifySelf::Stretch,
                };
            }
            Value::AlignSelf(as_val) => {
                style.rare_flex_mut().justify_self = match as_val {
                    AlignSelf::Auto => JustifySelf::Auto,
                    AlignSelf::Normal => JustifySelf::Normal,
                    AlignSelf::Stretch => JustifySelf::Stretch,
                    AlignSelf::FlexStart => JustifySelf::FlexStart,
                    AlignSelf::FlexEnd => JustifySelf::FlexEnd,
                    AlignSelf::Start => JustifySelf::Start,
                    AlignSelf::End => JustifySelf::End,
                    AlignSelf::Center => JustifySelf::Center,
                    AlignSelf::Baseline | AlignSelf::LastBaseline => JustifySelf::Baseline,
                    AlignSelf::SelfStart => JustifySelf::SelfStart,
                    AlignSelf::SelfEnd => JustifySelf::SelfEnd,
                    _ => JustifySelf::Auto,
                };
            }
            Value::JustifyItems(ji) => {
                style.rare_flex_mut().justify_self = match ji {
                    JustifyItems::Normal => JustifySelf::Normal,
                    JustifyItems::Stretch => JustifySelf::Stretch,
                    JustifyItems::FlexStart => JustifySelf::FlexStart,
                    JustifyItems::FlexEnd => JustifySelf::FlexEnd,
                    JustifyItems::Start => JustifySelf::Start,
                    JustifyItems::End => JustifySelf::End,
                    JustifyItems::Center => JustifySelf::Center,
                    JustifyItems::Baseline => JustifySelf::Baseline,
                    JustifyItems::LastBaseline => JustifySelf::LastBaseline,
                    JustifyItems::SelfStart => JustifySelf::SelfStart,
                    JustifyItems::SelfEnd => JustifySelf::SelfEnd,
                    JustifyItems::Left => JustifySelf::Left,
                    JustifyItems::Right => JustifySelf::Right,
                    _ => JustifySelf::Auto,
                };
            }
            Value::TextAlign(TextAlign::Center) => {
                style.rare_flex_mut().justify_self = JustifySelf::Center
            }
            Value::JustifyContent(jc) => {
                style.rare_flex_mut().justify_self = match jc {
                    JustifyContent::Normal => JustifySelf::Normal,
                    JustifyContent::FlexStart => JustifySelf::FlexStart,
                    JustifyContent::FlexEnd => JustifySelf::FlexEnd,
                    JustifyContent::Start => JustifySelf::Start,
                    JustifyContent::End => JustifySelf::End,
                    JustifyContent::Left => JustifySelf::Left,
                    JustifyContent::Right => JustifySelf::Right,
                    JustifyContent::Center => JustifySelf::Center,
                    _ => JustifySelf::Auto,
                };
            }
            Value::Keyword(kw) => {
                if let Some(js) = parse_justify_self_str(kw) {
                    style.rare_flex_mut().justify_self = js;
                }
            }
            Value::List(list) => {
                let s = list_to_str(list);
                if let Some(js) = parse_justify_self_str(&s) {
                    style.rare_flex_mut().justify_self = js;
                }
            }
            _ => {}
        },
        "align-items" => match val {
            Value::AlignItems(ai) => style.rare_flex_mut().align_items = *ai,
            Value::TextAlign(TextAlign::Center) => {
                style.rare_flex_mut().align_items = AlignItems::Center
            }
            Value::JustifyContent(jc) => {
                style.rare_flex_mut().align_items = match jc {
                    JustifyContent::Normal => AlignItems::Normal,
                    JustifyContent::FlexStart => AlignItems::FlexStart,
                    JustifyContent::FlexEnd => AlignItems::FlexEnd,
                    JustifyContent::Start | JustifyContent::Left => AlignItems::Start,
                    JustifyContent::End | JustifyContent::Right => AlignItems::End,
                    JustifyContent::Center => AlignItems::Center,
                    _ => AlignItems::Normal,
                };
            }
            Value::Keyword(kw) => {
                if let Some(ai) = parse_align_items_str(kw) {
                    style.rare_flex_mut().align_items = ai;
                }
            }
            Value::List(list) => {
                let s = list_to_str(list);
                if let Some(ai) = parse_align_items_str(&s) {
                    style.rare_flex_mut().align_items = ai;
                }
            }
            _ => {}
        },
        "align-self" => match val {
            Value::AlignSelf(as_val) => style.rare_flex_mut().align_self = *as_val,
            Value::AlignItems(ai) => {
                style.rare_flex_mut().align_self = match ai {
                    AlignItems::Normal => AlignSelf::Normal,
                    AlignItems::Stretch => AlignSelf::Stretch,
                    AlignItems::FlexStart => AlignSelf::FlexStart,
                    AlignItems::FlexEnd => AlignSelf::FlexEnd,
                    AlignItems::Start => AlignSelf::Start,
                    AlignItems::End => AlignSelf::End,
                    AlignItems::Center => AlignSelf::Center,
                    AlignItems::Baseline => AlignSelf::Baseline,
                    AlignItems::LastBaseline => AlignSelf::LastBaseline,
                    AlignItems::SelfStart => AlignSelf::SelfStart,
                    AlignItems::SelfEnd => AlignSelf::SelfEnd,
                    AlignItems::SafeCenter => AlignSelf::SafeCenter,
                    AlignItems::SafeFlexStart => AlignSelf::SafeFlexStart,
                    AlignItems::SafeFlexEnd => AlignSelf::SafeFlexEnd,
                    AlignItems::SafeStart => AlignSelf::SafeStart,
                    AlignItems::SafeEnd => AlignSelf::SafeEnd,
                    AlignItems::SafeSelfStart => AlignSelf::SafeSelfStart,
                    AlignItems::SafeSelfEnd => AlignSelf::SafeSelfEnd,
                    AlignItems::UnsafeCenter => AlignSelf::UnsafeCenter,
                    AlignItems::UnsafeFlexStart => AlignSelf::UnsafeFlexStart,
                    AlignItems::UnsafeFlexEnd => AlignSelf::UnsafeFlexEnd,
                    AlignItems::UnsafeStart => AlignSelf::UnsafeStart,
                    AlignItems::UnsafeEnd => AlignSelf::UnsafeEnd,
                    AlignItems::UnsafeSelfStart => AlignSelf::UnsafeSelfStart,
                    AlignItems::UnsafeSelfEnd => AlignSelf::UnsafeSelfEnd,
                };
            }
            Value::TextAlign(TextAlign::Center) => {
                style.rare_flex_mut().align_self = AlignSelf::Center
            }
            Value::JustifyContent(jc) => {
                style.rare_flex_mut().align_self = match jc {
                    JustifyContent::Normal => AlignSelf::Normal,
                    JustifyContent::FlexStart => AlignSelf::FlexStart,
                    JustifyContent::FlexEnd => AlignSelf::FlexEnd,
                    JustifyContent::Start | JustifyContent::Left => AlignSelf::Start,
                    JustifyContent::End | JustifyContent::Right => AlignSelf::End,
                    JustifyContent::Center => AlignSelf::Center,
                    _ => AlignSelf::Auto,
                };
            }
            Value::Keyword(kw) => {
                if let Some(as_val) = parse_align_self_str(kw) {
                    style.rare_flex_mut().align_self = as_val;
                }
            }
            Value::List(list) => {
                let s = list_to_str(list);
                if let Some(as_val) = parse_align_self_str(&s) {
                    style.rare_flex_mut().align_self = as_val;
                }
            }
            _ => {}
        },
        "align-content" => match val {
            Value::AlignContent(ac) => style.rare_flex_mut().align_content = *ac,
            Value::JustifyContent(jc) => {
                style.rare_flex_mut().align_content = match jc {
                    JustifyContent::Normal => AlignContent::Normal,
                    JustifyContent::FlexStart => AlignContent::FlexStart,
                    JustifyContent::FlexEnd => AlignContent::FlexEnd,
                    JustifyContent::Center => AlignContent::Center,
                    JustifyContent::SpaceBetween => AlignContent::SpaceBetween,
                    JustifyContent::SpaceAround => AlignContent::SpaceAround,
                    JustifyContent::SpaceEvenly => AlignContent::SpaceEvenly,
                    JustifyContent::Start | JustifyContent::Left => AlignContent::FlexStart,
                    JustifyContent::End | JustifyContent::Right => AlignContent::FlexEnd,
                };
            }
            Value::AlignItems(ai) => {
                style.rare_flex_mut().align_content = match ai {
                    AlignItems::Normal => AlignContent::Normal,
                    AlignItems::Stretch => AlignContent::Stretch,
                    AlignItems::FlexStart => AlignContent::FlexStart,
                    AlignItems::FlexEnd => AlignContent::FlexEnd,
                    AlignItems::Center => AlignContent::Center,
                    _ => AlignContent::Stretch,
                };
            }
            Value::TextAlign(TextAlign::Center) => {
                style.rare_flex_mut().align_content = AlignContent::Center
            }
            Value::Keyword(kw) => match kw.to_ascii_lowercase().as_str() {
                "normal" => style.rare_flex_mut().align_content = AlignContent::Normal,
                "stretch" => style.rare_flex_mut().align_content = AlignContent::Stretch,
                "flex-start" | "start" | "flow-start" => {
                    style.rare_flex_mut().align_content = AlignContent::FlexStart
                }
                "flex-end" | "end" | "flow-end" => {
                    style.rare_flex_mut().align_content = AlignContent::FlexEnd
                }
                "center" => style.rare_flex_mut().align_content = AlignContent::Center,
                "space-between" => style.rare_flex_mut().align_content = AlignContent::SpaceBetween,
                "space-around" => style.rare_flex_mut().align_content = AlignContent::SpaceAround,
                "space-evenly" => style.rare_flex_mut().align_content = AlignContent::SpaceEvenly,
                _ => {}
            },
            _ => {}
        },
        "flex-grow" => {
            if let Value::Number(n) = val {
                style.rare_flex_mut().flex_grow = (*n).max(0.0);
            } else if let Value::Length(l) = val {
                let num = l.to_px(style.font_size, style.root_font_size, 0.0);
                style.rare_flex_mut().flex_grow = num.max(0.0);
            }
        }
        "flex-shrink" => {
            if let Value::Number(n) = val {
                style.rare_flex_mut().flex_shrink = (*n).max(0.0);
            } else if let Value::Length(l) = val {
                let num = l.to_px(style.font_size, style.root_font_size, 0.0);
                style.rare_flex_mut().flex_shrink = num.max(0.0);
            }
        }
        "flex-basis" => match val {
            Value::Length(l) => style.rare_flex_mut().flex_basis = *l,
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "content" => style.rare_flex_mut().flex_basis = Length::Content,
                "min-content" => style.rare_flex_mut().flex_basis = Length::MinContent,
                "max-content" => style.rare_flex_mut().flex_basis = Length::MaxContent,
                "fit-content" => style.rare_flex_mut().flex_basis = Length::FitContent,
                "auto" => style.rare_flex_mut().flex_basis = Length::Auto,
                _ => {}
            },
            _ => {}
        },
        "row-gap" | "grid-row-gap" => {
            if let Value::Length(l) = val {
                let r = style.rare_flex_mut();
                r.row_gap = *l;
                r.has_explicit_row_gap = true;
            } else if let Value::Number(n) = val {
                let r = style.rare_flex_mut();
                r.row_gap = Length::Px(*n);
                r.has_explicit_row_gap = true;
            } else if let Value::Keyword(k) = val
                && k.eq_ignore_ascii_case("normal")
            {
                let r = style.rare_flex_mut();
                r.row_gap = Length::Px(0.0);
                r.has_explicit_row_gap = false;
            }
        }
        "column-gap" | "grid-column-gap" => {
            if let Value::Length(l) = val {
                let r = style.rare_flex_mut();
                r.column_gap = *l;
                r.has_explicit_column_gap = true;
            } else if let Value::Number(n) = val {
                let r = style.rare_flex_mut();
                r.column_gap = Length::Px(*n);
                r.has_explicit_column_gap = true;
            } else if let Value::Keyword(k) = val
                && k.eq_ignore_ascii_case("normal")
            {
                let r = style.rare_flex_mut();
                r.column_gap = Length::Px(0.0);
                r.has_explicit_column_gap = false;
            }
        }
        "fit-tolerance" => {
            if let Value::Length(l) = val {
                style.rare_grid_mut().fit_tolerance = *l;
            } else if let Value::Percentage(p) = val {
                style.rare_grid_mut().fit_tolerance = Length::Percent(*p);
            } else if let Value::Number(n) = val
                && *n == 0.0
            {
                style.rare_grid_mut().fit_tolerance = Length::Px(0.0);
            } else if let Value::Keyword(k) = val {
                if k.eq_ignore_ascii_case("infinite") {
                    style.rare_grid_mut().fit_tolerance = Length::Px(f32::INFINITY);
                } else if k.eq_ignore_ascii_case("normal") {
                    style.rare_grid_mut().fit_tolerance = Length::Em(1.0);
                }
            }
        }
        "order" => {
            if let Value::Number(n) = val {
                style.rare_flex_mut().order = *n as i32;
            } else if let Value::Length(Length::Px(px)) = val {
                style.rare_flex_mut().order = *px as i32;
            }
        }
        "grid-template-columns" => {
            if let Value::Keyword(k) = val
                && k.eq_ignore_ascii_case("none")
            {
                let rare = style.rare_grid_mut();
                rare.grid_template_columns.clear();
                rare.grid_column_lines.clear();
            } else if let Value::GridTrackListWithLines { tracks, lines } = val {
                let rare = style.rare_grid_mut();
                rare.grid_template_columns = tracks.clone();
                rare.grid_column_lines = lines.clone();
            } else {
                style.rare_grid_mut().grid_template_columns = value_to_track_list(val);
            }
        }
        "grid-template-rows" => {
            if let Value::Keyword(k) = val
                && k.eq_ignore_ascii_case("none")
            {
                let rare = style.rare_grid_mut();
                rare.grid_template_rows.clear();
                rare.grid_row_lines.clear();
            } else if let Value::GridTrackListWithLines { tracks, lines } = val {
                let rare = style.rare_grid_mut();
                rare.grid_template_rows = tracks.clone();
                rare.grid_row_lines = lines.clone();
            } else {
                style.rare_grid_mut().grid_template_rows = value_to_track_list(val);
            }
        }
        "grid-auto-columns" => {
            if let Value::Keyword(k) = val
                && k.eq_ignore_ascii_case("auto")
            {
                style.rare_grid_mut().grid_auto_columns.clear();
            } else if let Value::GridTrackListWithLines { tracks, .. } = val {
                style.rare_grid_mut().grid_auto_columns = tracks.clone();
            } else {
                style.rare_grid_mut().grid_auto_columns = value_to_track_list(val);
            }
        }
        "grid-auto-rows" => {
            if let Value::Keyword(k) = val
                && k.eq_ignore_ascii_case("auto")
            {
                style.rare_grid_mut().grid_auto_rows.clear();
            } else if let Value::GridTrackListWithLines { tracks, .. } = val {
                style.rare_grid_mut().grid_auto_rows = tracks.clone();
            } else {
                style.rare_grid_mut().grid_auto_rows = value_to_track_list(val);
            }
        }
        "grid-auto-flow" => match val {
            Value::GridAutoFlow(flow) => style.rare_grid_mut().grid_auto_flow = *flow,
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "column" => style.rare_grid_mut().grid_auto_flow = GridAutoFlow::Column,
                "column dense" | "dense column" => {
                    style.rare_grid_mut().grid_auto_flow = GridAutoFlow::ColumnDense
                }
                "row dense" | "dense row" | "dense" => {
                    style.rare_grid_mut().grid_auto_flow = GridAutoFlow::RowDense
                }
                _ => style.rare_grid_mut().grid_auto_flow = GridAutoFlow::Row,
            },
            _ => {}
        },
        "grid-template-areas" => {
            if let Value::Keyword(k) = val
                && k.eq_ignore_ascii_case("none")
            {
                style.rare_grid_mut().grid_template_areas.clear();
            } else {
                style.rare_grid_mut().grid_template_areas = value_to_template_areas(val);
            }
        }
        "grid-column-start" => {
            style.rare_grid_mut().grid_column_start = value_to_placement(val);
        }
        "grid-column-end" => {
            style.rare_grid_mut().grid_column_end = value_to_placement(val);
        }
        "grid-row-start" => {
            style.rare_grid_mut().grid_row_start = value_to_placement(val);
        }
        "grid-row-end" => {
            style.rare_grid_mut().grid_row_end = value_to_placement(val);
        }
        _ => return false,
    }
    true
}
