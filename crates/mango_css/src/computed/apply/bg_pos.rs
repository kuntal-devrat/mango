//! CSS `background-position`, `background-position-x`, and `background-position-y` helpers.

use crate::values::{CalcLength, Float, JustifyContent, Length, TextAlign, Value, VerticalAlign};

pub(crate) fn parse_position_len(val: &Value) -> Option<Length> {
    match val {
        Value::Length(l) => Some(*l),
        Value::Percentage(p) => Some(Length::Percent(*p)),
        Value::TextAlign(TextAlign::Center) => Some(Length::Percent(50.0)),
        Value::JustifyContent(JustifyContent::Left) | Value::Float(Float::Left) => {
            Some(Length::Percent(0.0))
        }
        Value::JustifyContent(JustifyContent::Right) | Value::Float(Float::Right) => {
            Some(Length::Percent(100.0))
        }
        Value::VerticalAlign(VerticalAlign::Top) => Some(Length::Percent(0.0)),
        Value::VerticalAlign(VerticalAlign::Bottom) => Some(Length::Percent(100.0)),
        Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
            "left" | "top" => Some(Length::Percent(0.0)),
            "center" => Some(Length::Percent(50.0)),
            "right" | "bottom" => Some(Length::Percent(100.0)),
            _ => None,
        },
        _ => None,
    }
}

fn edge_offset_len(pct: f32, offset: &Value) -> Option<Length> {
    let off = match offset {
        Value::Length(l) => *l,
        Value::Percentage(p) => Length::Percent(*p),
        Value::Number(n) if *n == 0.0 => Length::Px(0.0),
        _ => return None,
    };
    if pct == 0.0 {
        return Some(off);
    }
    if pct == 100.0 {
        return Some(match off {
            Length::Px(px) => Length::Calc(CalcLength {
                px: -px,
                percent: 100.0,
                has_percent: true,
                ..Default::default()
            }),
            Length::Percent(p) => Length::Percent(100.0 - p),
            Length::Em(em) => Length::Calc(CalcLength {
                em: -em,
                percent: 100.0,
                has_percent: true,
                ..Default::default()
            }),
            Length::Rem(rem) => Length::Calc(CalcLength {
                rem: -rem,
                percent: 100.0,
                has_percent: true,
                ..Default::default()
            }),
            other => other,
        });
    }
    None
}

fn position_edge_keyword(v: &Value, is_y: bool) -> Option<f32> {
    match v {
        Value::JustifyContent(JustifyContent::Left) | Value::Float(Float::Left) if !is_y => {
            Some(0.0)
        }
        Value::JustifyContent(JustifyContent::Right) | Value::Float(Float::Right) if !is_y => {
            Some(100.0)
        }
        Value::VerticalAlign(VerticalAlign::Top) if is_y => Some(0.0),
        Value::VerticalAlign(VerticalAlign::Bottom) if is_y => Some(100.0),
        Value::Keyword(k) => match (is_y, k.to_ascii_lowercase().as_str()) {
            (false, "left") | (true, "top") => Some(0.0),
            (false, "right") | (true, "bottom") => Some(100.0),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn parse_position_axis(val: &Value, is_y: bool) -> Option<Length> {
    if let Value::List(items) = val {
        if items.len() == 1 {
            return parse_position_len(&items[0]);
        }
        if items.len() == 2 {
            if let Some(pct) = position_edge_keyword(&items[0], is_y) {
                return edge_offset_len(pct, &items[1]);
            }
            if let Some(pct) = position_edge_keyword(&items[1], is_y) {
                return edge_offset_len(pct, &items[0]);
            }
        }
        return None;
    }
    parse_position_len(val)
}

pub(crate) fn parse_position_val(val: &Value) -> Option<(Length, Length)> {
    match val {
        Value::Length(l) => Some((*l, Length::Percent(50.0))),
        Value::Percentage(p) => Some((Length::Percent(*p), Length::Percent(50.0))),
        Value::TextAlign(TextAlign::Center) => Some((Length::Percent(50.0), Length::Percent(50.0))),
        Value::JustifyContent(JustifyContent::Left) | Value::Float(Float::Left) => {
            Some((Length::Percent(0.0), Length::Percent(50.0)))
        }
        Value::JustifyContent(JustifyContent::Right) | Value::Float(Float::Right) => {
            Some((Length::Percent(100.0), Length::Percent(50.0)))
        }
        Value::VerticalAlign(VerticalAlign::Top) => {
            Some((Length::Percent(50.0), Length::Percent(0.0)))
        }
        Value::VerticalAlign(VerticalAlign::Bottom) => {
            Some((Length::Percent(50.0), Length::Percent(100.0)))
        }
        Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
            "center" => Some((Length::Percent(50.0), Length::Percent(50.0))),
            "top" => Some((Length::Percent(50.0), Length::Percent(0.0))),
            "bottom" => Some((Length::Percent(50.0), Length::Percent(100.0))),
            "left" => Some((Length::Percent(0.0), Length::Percent(50.0))),
            "right" => Some((Length::Percent(100.0), Length::Percent(50.0))),
            _ => None,
        },
        Value::List(items) => {
            if items.is_empty() {
                return None;
            }
            if let Some(Value::List(sub)) = items.first() {
                return parse_position_val(&Value::List(sub.clone()));
            }
            if items.len() == 1 {
                let x = parse_position_len(&items[0])?;
                Some((x, Length::Percent(50.0)))
            } else if items.len() == 2 {
                let x = parse_position_len(&items[0])?;
                let y = parse_position_len(&items[1])?;
                Some((x, y))
            } else if items.len() == 4
                && let (Some(px), Some(py)) = (
                    position_edge_keyword(&items[0], false),
                    position_edge_keyword(&items[2], true),
                )
            {
                Some((
                    edge_offset_len(px, &items[1])?,
                    edge_offset_len(py, &items[3])?,
                ))
            } else if items.len() == 3 {
                if let Some(px) = position_edge_keyword(&items[0], false) {
                    let x = edge_offset_len(px, &items[1])?;
                    let y = parse_position_len(&items[2])?;
                    Some((x, y))
                } else if let Some(py) = position_edge_keyword(&items[1], true) {
                    let x = parse_position_len(&items[0])?;
                    let y = edge_offset_len(py, &items[2])?;
                    Some((x, y))
                } else {
                    None
                }
            } else {
                None
            }
        }
        _ => None,
    }
}
