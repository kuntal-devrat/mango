//! Validation of CSS property names and values according to W3C specifications.

use crate::values::{Display, Length, Value};

/// Returns true if `val` is a valid CSS-wide keyword.
#[inline]
pub fn is_css_wide_keyword(val: &Value) -> bool {
    if let Value::Keyword(k) = val {
        k.eq_ignore_ascii_case("initial")
            || k.eq_ignore_ascii_case("inherit")
            || k.eq_ignore_ascii_case("unset")
            || k.eq_ignore_ascii_case("revert")
            || k.eq_ignore_ascii_case("revert-layer")
            || k.eq_ignore_ascii_case("revert-rule")
    } else {
        false
    }
}

fn is_valid_margin_val(v: &Value) -> bool {
    match v {
        Value::Length(len) => match len {
            Length::Px(_) | Length::Percent(_) | Length::Auto | Length::Anchor { .. } => true,
            Length::Calc(_)
            | Length::Em(_)
            | Length::Ex(_)
            | Length::Rem(_)
            | Length::Vw(_)
            | Length::Vh(_)
            | Length::Vmin(_)
            | Length::Vmax(_)
            | Length::Cqw(_)
            | Length::Cqh(_)
            | Length::Cqi(_)
            | Length::Cqb(_)
            | Length::Cqmin(_)
            | Length::Cqmax(_) => true,
            Length::Math(expr) => !expr.is_dimensionless_number(),
            _ => false,
        },
        Value::Number(n) if *n == 0.0 => true,
        _ => false,
    }
}

fn is_valid_padding_val(v: &Value) -> bool {
    match v {
        Value::Length(len) => match len {
            Length::Px(px) => *px >= 0.0,
            Length::Percent(pct) => *pct >= 0.0,
            Length::Calc(_)
            | Length::Em(_)
            | Length::Ex(_)
            | Length::Rem(_)
            | Length::Vw(_)
            | Length::Vh(_)
            | Length::Vmin(_)
            | Length::Vmax(_)
            | Length::Cqw(_)
            | Length::Cqh(_)
            | Length::Cqi(_)
            | Length::Cqb(_)
            | Length::Cqmin(_)
            | Length::Cqmax(_) => true,
            Length::Math(expr) => !expr.is_dimensionless_number(),
            _ => false,
        },
        Value::Number(n) if *n == 0.0 => true,
        _ => false,
    }
}

/// Returns true if `value` contains a `var()` reference (at any nesting depth).
///
/// Per CSS Variables Level 1 § 2.2, a declaration whose value contains `var()`
/// cannot be validated at parse time: it is only *invalid at computed-value time*
/// if the referenced custom property is missing and has no fallback. Therefore the
/// parse-time grammar check must accept any property value that mentions `var()`.
fn value_contains_var(value: &Value) -> bool {
    match value {
        Value::Var { .. } => true,
        Value::List(items) => items.iter().any(value_contains_var),
        Value::Gradient(g) => gradient_contains_var(g),
        _ => false,
    }
}

fn gradient_contains_var(g: &crate::values::Gradient) -> bool {
    // Gradients embed custom-property references inside their color stops.
    g.stops().iter().any(|s| s.var_name.is_some())
}

/// Validates the grammar of a `<color>` property value.
fn is_valid_color_value(prop: &str, value: &Value) -> bool {
    let canonical = |s: &str| crate::values::color::is_valid_color_string(s);

    if prop == "scrollbar-color" {
        return match value {
            Value::Keyword(k) => k.eq_ignore_ascii_case("auto"),
            Value::Color(_) => true,
            Value::String(s) => s.eq_ignore_ascii_case("auto") || canonical(s),
            Value::List(items) => {
                !items.is_empty()
                    && items.len() <= 2
                    && items.iter().all(|v| match v {
                        Value::Color(_) | Value::CurrentColor => true,
                        Value::Keyword(k) | Value::String(k) => canonical(k),
                        _ => false,
                    })
            }
            _ => false,
        };
    }

    match value {
        Value::Color(_) | Value::CurrentColor => true,
        Value::Keyword(k) | Value::String(k) => canonical(k),
        // Values with unresolved math/variables are validated at computed-value
        // time (CSS Variables Level 1 § 2.2).
        Value::Var { .. } => true,
        _ => false,
    }
}

/// Returns true if `value` is valid for `property_name` under W3C CSS grammar.
pub fn is_valid_property_value(property_name: &str, value: &Value) -> bool {
    // Custom properties accept any non-empty CSS value
    if property_name.starts_with("--") {
        return true;
    }

    // CSS Variables Level 1 § 2.2: a declaration containing `var()` is always
    // syntactically valid; it is resolved (or invalidated) at computed-value time.
    if value_contains_var(value) {
        return true;
    }

    let prop: std::borrow::Cow<'_, str> = if property_name.bytes().any(|b| b.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(property_name.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(property_name)
    };

    // NOTE: we deliberately do *not* reject declarations whose property name is
    // unknown to `CssPropertyId`. That registry is an optimisation, not the
    // engine's support matrix: the cascade/apply layer already ignores properties
    // it does not implement, so dropping them here would only hide them from the
    // computed style. Only the value grammar is checked here, and only for the
    // properties that have explicit rules below (everything else falls through to
    // `true`).

    // CSS-wide keywords are accepted on any valid standard property
    if is_css_wide_keyword(value) {
        return true;
    }

    // `<color>` properties: only actual color values are accepted. Without this
    // guard any token that happened to parse as a generic value (`4`, `auto`,
    // `10deg`) was accepted as a color.
    if prop == "scrollbar-color" || crate::values::color::is_color_property(&prop) {
        return is_valid_color_value(&prop, value);
    }
    if matches!(
        prop.as_ref(),
        "border-color" | "border-block-color" | "border-inline-color"
    ) {
        return match value {
            Value::Color(_) | Value::CurrentColor => true,
            Value::Keyword(k) | Value::String(k) => crate::values::color::is_valid_color_string(k),
            Value::List(items) => {
                (1..=4).contains(&items.len())
                    && items.iter().all(|v| match v {
                        Value::Color(_) | Value::CurrentColor => true,
                        Value::Keyword(k) | Value::String(k) => {
                            crate::values::color::is_valid_color_string(k)
                        }
                        _ => false,
                    })
            }
            _ => false,
        };
    }

    match prop.as_ref() {
        "all" => is_css_wide_keyword(value),

        "clear" => matches!(value, Value::Clear(_)),
        "float" => matches!(value, Value::Float(_)),
        "visibility" => matches!(value, Value::Visibility(_)),
        "content-visibility" => match value {
            Value::Keyword(k) | Value::String(k) => {
                k.eq_ignore_ascii_case("visible")
                    || k.eq_ignore_ascii_case("auto")
                    || k.eq_ignore_ascii_case("hidden")
            }
            Value::BorderStyle(crate::values::BorderStyle::Hidden)
            | Value::Overflow(
                crate::values::Overflow::Visible
                | crate::values::Overflow::Hidden
                | crate::values::Overflow::Auto,
            )
            | Value::Visibility(
                crate::values::Visibility::Visible | crate::values::Visibility::Hidden,
            )
            | Value::Length(Length::Auto) => true,
            _ => false,
        },
        "display" => matches!(value, Value::Display(_)),
        "position" => matches!(value, Value::Position(_)),
        "box-sizing" => matches!(value, Value::BoxSizing(_)),
        "frame-sizing" => matches!(value, Value::FrameSizing(_)),
        "overflow" => match value {
            Value::Overflow(_) => true,
            Value::List(items) => {
                items.len() == 2 && items.iter().all(|v| matches!(v, Value::Overflow(_)))
            }
            _ => false,
        },
        "overflow-x" | "overflow-y" => matches!(value, Value::Overflow(_)),

        "width" | "min-width" | "height" | "min-height" => match value {
            Value::Length(len) => match len {
                Length::Px(px) => *px >= 0.0,
                Length::Percent(pct) => *pct >= 0.0,
                Length::Auto
                | Length::MinContent
                | Length::MaxContent
                | Length::FitContent
                | Length::Stretch => true,
                Length::Calc(_)
                | Length::Em(_)
                | Length::Ex(_)
                | Length::Rem(_)
                | Length::Vw(_)
                | Length::Vh(_)
                | Length::Vmin(_)
                | Length::Vmax(_)
                | Length::Cqw(_)
                | Length::Cqh(_)
                | Length::Cqi(_)
                | Length::Cqb(_)
                | Length::Cqmin(_)
                | Length::Cqmax(_) => true,
                Length::Math(expr) => !expr.is_dimensionless_number(),
                _ => false,
            },
            Value::AlignItems(crate::values::AlignItems::Stretch) => true,
            Value::Keyword(k)
                if k.eq_ignore_ascii_case("stretch")
                    || k.eq_ignore_ascii_case("-webkit-fill-available") =>
            {
                true
            }
            Value::Number(n) if *n == 0.0 => true,
            _ => false,
        },

        "max-width" | "max-height" => match value {
            Value::Keyword(k)
                if k.eq_ignore_ascii_case("none")
                    || k.eq_ignore_ascii_case("stretch")
                    || k.eq_ignore_ascii_case("-webkit-fill-available") =>
            {
                true
            }
            Value::AlignItems(crate::values::AlignItems::Stretch) => true,
            Value::Length(len) => match len {
                Length::Px(px) => *px >= 0.0,
                Length::Percent(pct) => *pct >= 0.0,
                Length::MinContent | Length::MaxContent | Length::FitContent | Length::Stretch => {
                    true
                }
                Length::Calc(_)
                | Length::Em(_)
                | Length::Ex(_)
                | Length::Rem(_)
                | Length::Vw(_)
                | Length::Vh(_)
                | Length::Vmin(_)
                | Length::Vmax(_)
                | Length::Cqw(_)
                | Length::Cqh(_)
                | Length::Cqi(_)
                | Length::Cqb(_)
                | Length::Cqmin(_)
                | Length::Cqmax(_) => true,
                Length::Math(expr) => !expr.is_dimensionless_number(),
                _ => false, // Auto is invalid for max-width/max-height!
            },
            Value::Number(n) if *n == 0.0 => true,
            _ => false,
        },

        "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => {
            is_valid_margin_val(value)
        }

        "margin" => match value {
            Value::List(list) => {
                !list.is_empty() && list.len() <= 4 && list.iter().all(is_valid_margin_val)
            }
            single => is_valid_margin_val(single),
        },

        "padding-top" | "padding-right" | "padding-bottom" | "padding-left" => {
            is_valid_padding_val(value)
        }

        "padding" => match value {
            Value::List(list) => {
                !list.is_empty() && list.len() <= 4 && list.iter().all(is_valid_padding_val)
            }
            single => is_valid_padding_val(single),
        },

        "top" | "right" | "bottom" | "left" | "inset-block-start" | "inset-block-end"
        | "inset-inline-start" | "inset-inline-end" => is_valid_margin_val(value),

        "inset" => match value {
            Value::List(list) => {
                !list.is_empty() && list.len() <= 4 && list.iter().all(is_valid_margin_val)
            }
            single => is_valid_margin_val(single),
        },

        "inset-block" | "inset-inline" => match value {
            Value::List(list) => {
                !list.is_empty() && list.len() <= 2 && list.iter().all(is_valid_margin_val)
            }
            single => is_valid_margin_val(single),
        },

        "margin-trim" => {
            let validate_items = |items: &[&str]| -> bool {
                if items.is_empty() {
                    false
                } else if items.len() == 1 && items[0] == "none" {
                    true
                } else {
                    let mut has_b = false;
                    let mut has_i = false;
                    let mut has_bs = false;
                    let mut has_be = false;
                    let mut has_is = false;
                    let mut has_ie = false;
                    for &item in items {
                        match item {
                            "block" if !has_b && !has_bs && !has_be => has_b = true,
                            "inline" if !has_i && !has_is && !has_ie => has_i = true,
                            "block-start" if !has_b && !has_bs => has_bs = true,
                            "block-end" if !has_b && !has_be => has_be = true,
                            "inline-start" if !has_i && !has_is => has_is = true,
                            "inline-end" if !has_i && !has_ie => has_ie = true,
                            _ => return false,
                        }
                    }
                    true
                }
            };
            match value {
                Value::Keyword(k) | Value::String(k) => {
                    let lower = k.to_ascii_lowercase();
                    let items: Vec<&str> = lower.split_whitespace().collect();
                    validate_items(&items)
                }
                Value::Display(Display::Block | Display::Inline) => true,
                Value::List(list) => {
                    let parts: Vec<String> = list
                        .iter()
                        .filter_map(|v| match v {
                            Value::Keyword(k) | Value::String(k) => Some(k.to_ascii_lowercase()),
                            Value::Display(Display::Block) => Some("block".to_string()),
                            Value::Display(Display::Inline) => Some("inline".to_string()),
                            _ => None,
                        })
                        .collect();
                    if parts.len() != list.len() {
                        false
                    } else {
                        let str_parts: Vec<&str> = parts.iter().map(|s| s.as_str()).collect();
                        validate_items(&str_parts)
                    }
                }
                _ => false,
            }
        }

        "z-index" => match value {
            Value::Keyword(k) if k.eq_ignore_ascii_case("auto") => true,
            Value::Length(Length::Auto) => true,
            Value::Number(n) => n.fract() == 0.0,
            Value::Length(Length::Calc(_) | Length::Math(_)) => true,
            _ => false,
        },

        "order" => match value {
            Value::Number(n) => n.fract() == 0.0,
            _ => false,
        },

        "flex-grow" | "flex-shrink" => match value {
            Value::Number(n) => *n >= 0.0,
            Value::Length(Length::Calc(_) | Length::Math(_)) => true,
            _ => false,
        },

        "flex-basis" => match value {
            Value::Length(len) => match len {
                Length::Px(px) => *px >= 0.0,
                Length::Percent(pct) => *pct >= 0.0,
                Length::Auto
                | Length::Content
                | Length::MinContent
                | Length::MaxContent
                | Length::FitContent => true,
                Length::Calc(_)
                | Length::Math(_)
                | Length::Em(_)
                | Length::Ex(_)
                | Length::Rem(_)
                | Length::Vw(_)
                | Length::Vh(_)
                | Length::Vmin(_)
                | Length::Vmax(_)
                | Length::Cqw(_)
                | Length::Cqh(_)
                | Length::Cqi(_)
                | Length::Cqb(_)
                | Length::Cqmin(_)
                | Length::Cqmax(_) => true,
                _ => false,
            },
            Value::Number(n) if *n == 0.0 => true,
            _ => false,
        },

        "overlay" => match value {
            Value::Keyword(k) => k.eq_ignore_ascii_case("none") || k.eq_ignore_ascii_case("auto"),
            Value::Length(Length::Auto) => true,
            _ => false,
        },

        "flex-direction" => match value {
            Value::FlexDirection(_) => true,
            Value::Keyword(k) => {
                k.eq_ignore_ascii_case("row")
                    || k.eq_ignore_ascii_case("row-reverse")
                    || k.eq_ignore_ascii_case("column")
                    || k.eq_ignore_ascii_case("column-reverse")
            }
            _ => false,
        },

        "flex-wrap" => match value {
            Value::FlexWrap(_) => true,
            Value::Keyword(k) => {
                k.eq_ignore_ascii_case("nowrap")
                    || k.eq_ignore_ascii_case("wrap")
                    || k.eq_ignore_ascii_case("wrap-reverse")
                    || k.eq_ignore_ascii_case("balance")
                    || k.eq_ignore_ascii_case("wrap-reverse balance")
            }
            _ => false,
        },

        "flex-line-count" => match value {
            Value::Number(n) => *n >= 1.0 && n.fract() == 0.0,
            Value::Length(Length::Calc(_) | Length::Math(_)) => true,
            _ => false,
        },

        "contain-intrinsic-width"
        | "contain-intrinsic-height"
        | "contain-intrinsic-inline-size"
        | "contain-intrinsic-block-size" => parse_contain_intrinsic_single(value).is_some(),
        "contain-intrinsic-size" => parse_contain_intrinsic_pair(value).is_some(),

        "align-self" => matches!(value, Value::AlignSelf(_)),
        "justify-self" => matches!(value, Value::JustifySelf(_)),
        "place-self" => match value {
            Value::List(list) if list.len() == 2 => {
                matches!(list[0], Value::AlignSelf(_)) && matches!(list[1], Value::JustifySelf(_))
            }
            _ => false,
        },

        _ => true,
    }
}

fn is_valid_cis_length(v: &Value) -> Option<Length> {
    match v {
        Value::Number(n) if *n == 0.0 => Some(Length::Px(0.0)),
        Value::Length(len) => match len {
            Length::Px(px) if *px >= 0.0 => Some(*len),
            Length::Em(n)
            | Length::Ex(n)
            | Length::Rem(n)
            | Length::Vw(n)
            | Length::Vh(n)
            | Length::Vmin(n)
            | Length::Vmax(n)
            | Length::Cqw(n)
            | Length::Cqh(n)
            | Length::Cqi(n)
            | Length::Cqb(n)
            | Length::Cqmin(n)
            | Length::Cqmax(n)
                if *n >= 0.0 =>
            {
                Some(*len)
            }
            Length::Calc(_) => Some(*len),
            Length::Math(expr) if !expr.is_dimensionless_number() => Some(*len),
            _ => None,
        },
        _ => None,
    }
}

fn is_auto_tok(v: &Value) -> bool {
    matches!(v, Value::Length(Length::Auto))
        || matches!(v, Value::Keyword(k) | Value::String(k) if k.eq_ignore_ascii_case("auto"))
}

fn is_none_tok(v: &Value) -> bool {
    matches!(v, Value::Keyword(k) | Value::String(k) if k.eq_ignore_ascii_case("none"))
}

fn consume_cis_item(slice: &[Value]) -> Option<((bool, Option<Length>), usize)> {
    let first = slice.first()?;
    if is_auto_tok(first) {
        let second = slice.get(1)?;
        if is_none_tok(second) {
            return Some(((true, None), 2));
        }
        if let Some(len) = is_valid_cis_length(second) {
            return Some(((true, Some(len)), 2));
        }
        return None;
    }
    if is_none_tok(first) {
        return Some(((false, None), 1));
    }
    if let Some(len) = is_valid_cis_length(first) {
        return Some(((false, Some(len)), 1));
    }
    None
}

/// Parses a single `contain-intrinsic-{width,height,inline-size,block-size}` value
/// matching `none | [ auto? <length [0,∞]> ] | auto none`.
pub(crate) fn parse_contain_intrinsic_single(value: &Value) -> Option<(bool, Option<Length>)> {
    let items: std::borrow::Cow<'_, [Value]> = match value {
        Value::List(l) => std::borrow::Cow::Borrowed(l.as_slice()),
        single => std::borrow::Cow::Owned(vec![single.clone()]),
    };
    let (parsed, consumed) = consume_cis_item(&items)?;
    if consumed == items.len() {
        Some(parsed)
    } else {
        None
    }
}

pub(crate) type ContainIntrinsicPair = ((bool, Option<Length>), (bool, Option<Length>));

/// Parses a `contain-intrinsic-size` shorthand value (`<longhand>{1,2}`).
pub(crate) fn parse_contain_intrinsic_pair(value: &Value) -> Option<ContainIntrinsicPair> {
    let items: &[Value] = match value {
        Value::List(l) => l.as_slice(),
        single => std::slice::from_ref(single),
    };
    let (first, c1) = consume_cis_item(items)?;
    if c1 == items.len() {
        return Some((first, first));
    }
    let (second, c2) = consume_cis_item(&items[c1..])?;
    if c1 + c2 == items.len() {
        Some((first, second))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::Value;
    use mango_core::Color;

    #[test]
    fn color_longhands_reject_non_colors() {
        for bad in ["4", "auto", "top", "current-Color"] {
            let decls = crate::parse_declaration_list(&format!("color: {bad}"));
            assert!(decls.is_empty(), "color: {bad} should be rejected");
        }
    }

    #[test]
    fn border_color_shorthand_accepts_one_to_four_colors() {
        let two = Value::List(vec![
            Value::Color(Color::rgb(255, 0, 0)),
            Value::Color(Color::rgb(0, 0, 255)),
        ]);
        assert!(is_valid_property_value("border-color", &two));
        let invalid = Value::List(vec![Value::Color(Color::rgb(1, 2, 3)), Value::Number(4.0)]);
        assert!(!is_valid_property_value("border-color", &invalid));
        assert!(is_valid_property_value(
            "scrollbar-color",
            &Value::Keyword("auto".into())
        ));
    }
}
