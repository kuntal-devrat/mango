//! Shorthand expansion for box model: margins, padding, insets, border-radius, overflow.

use crate::properties::Declaration;
use crate::property_id::CssPropertyId;
use crate::values::Value;

fn decl_for_name(name: &str, value: Value, important: bool) -> Declaration {
    match CssPropertyId::from_name(name) {
        Some(id) => Declaration::from_id(id, value, important),
        None => Declaration::new(name, value, important),
    }
}

fn expand_four_corners(
    tl_prop: &str,
    tr_prop: &str,
    br_prop: &str,
    bl_prop: &str,
    fallback_prop: &str,
    value: &Value,
    important: bool,
) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };

    let (tl, tr, br, bl) = match values.len() {
        1 => (
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
        ),
        2 => (
            values[0].clone(),
            values[1].clone(),
            values[0].clone(),
            values[1].clone(),
        ),
        3 => (
            values[0].clone(),
            values[1].clone(),
            values[2].clone(),
            values[1].clone(),
        ),
        4 => (
            values[0].clone(),
            values[1].clone(),
            values[2].clone(),
            values[3].clone(),
        ),
        _ => return vec![Declaration::new(fallback_prop, value.clone(), important)],
    };

    vec![
        Declaration::new(tl_prop, tl, important),
        Declaration::new(tr_prop, tr, important),
        Declaration::new(br_prop, br, important),
        Declaration::new(bl_prop, bl, important),
    ]
}

pub(crate) fn expand_border_radius_shorthand(value: &Value, important: bool) -> Vec<Declaration> {
    expand_four_corners(
        "border-top-left-radius",
        "border-top-right-radius",
        "border-bottom-right-radius",
        "border-bottom-left-radius",
        "border-radius",
        value,
        important,
    )
}

pub(crate) fn expand_corner_shape_shorthand(value: &Value, important: bool) -> Vec<Declaration> {
    expand_four_corners(
        "corner-top-left-shape",
        "corner-top-right-shape",
        "corner-bottom-right-shape",
        "corner-bottom-left-shape",
        "corner-shape",
        value,
        important,
    )
}

/// Expands overflow shorthand into overflow-x and overflow-y.
pub(crate) fn expand_overflow_shorthand(value: &Value, important: bool) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };

    let (ox, oy) = match values.len() {
        1 => (values[0].clone(), values[0].clone()),
        2 => (values[0].clone(), values[1].clone()),
        _ => return vec![Declaration::new("overflow", value.clone(), important)],
    };

    vec![
        Declaration::new("overflow-x", ox, important),
        Declaration::new("overflow-y", oy, important),
    ]
}

/// Expands list-style shorthand into list-style-type and list-style-position.
pub(crate) fn expand_list_style_shorthand(value: &Value, important: bool) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };

    let mut decls = Vec::new();
    for v in values {
        match v {
            Value::ListStyleType(_) => {
                decls.push(Declaration::new("list-style-type", v.clone(), important));
            }
            Value::ListStylePosition(_) => {
                decls.push(Declaration::new(
                    "list-style-position",
                    v.clone(),
                    important,
                ));
            }
            _ => {}
        }
    }
    if decls.is_empty() {
        vec![Declaration::new(
            "list-style-type",
            value.clone(),
            important,
        )]
    } else {
        decls
    }
}

/// Expands 1, 2, 3, or 4-value box shorthands (margin / padding).
pub(crate) fn expand_four_sides(prefix: &str, value: &Value, important: bool) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };

    for v in values {
        let is_css_wide_or_var = match v {
            Value::Keyword(k) => matches!(
                k.to_ascii_lowercase().as_str(),
                "initial" | "inherit" | "unset" | "revert" | "revert-layer"
            ),
            Value::Var { .. } => true,
            _ => false,
        };
        let is_valid = is_css_wide_or_var
            || match prefix {
                "padding" => match v {
                    Value::Length(len) => match len {
                        crate::values::Length::Px(px) => *px >= 0.0,
                        crate::values::Length::Percent(pct) => *pct >= 0.0,
                        crate::values::Length::Calc(_)
                        | crate::values::Length::Math(_)
                        | crate::values::Length::Em(_)
                        | crate::values::Length::Rem(_)
                        | crate::values::Length::Vw(_)
                        | crate::values::Length::Vh(_)
                        | crate::values::Length::Vmin(_)
                        | crate::values::Length::Vmax(_) => true,
                        _ => false,
                    },
                    _ => false,
                },
                "margin" => match v {
                    Value::Length(len) => matches!(
                        len,
                        crate::values::Length::Px(_)
                            | crate::values::Length::Percent(_)
                            | crate::values::Length::Auto
                            | crate::values::Length::Calc(_)
                            | crate::values::Length::Math(_)
                            | crate::values::Length::Em(_)
                            | crate::values::Length::Rem(_)
                            | crate::values::Length::Vw(_)
                            | crate::values::Length::Vh(_)
                            | crate::values::Length::Vmin(_)
                            | crate::values::Length::Vmax(_)
                    ),
                    _ => false,
                },
                _ => true,
            };
        if !is_valid {
            return Vec::new();
        }
    }

    let (top, right, bottom, left) = match values.len() {
        1 => (
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
        ),
        2 => (
            values[0].clone(),
            values[1].clone(),
            values[0].clone(),
            values[1].clone(),
        ),
        3 => (
            values[0].clone(),
            values[1].clone(),
            values[2].clone(),
            values[1].clone(),
        ),
        4 => (
            values[0].clone(),
            values[1].clone(),
            values[2].clone(),
            values[3].clone(),
        ),
        _ => return Vec::new(),
    };

    match prefix {
        "margin" => vec![
            Declaration::from_id(CssPropertyId::MarginTop, top, important),
            Declaration::from_id(CssPropertyId::MarginRight, right, important),
            Declaration::from_id(CssPropertyId::MarginBottom, bottom, important),
            Declaration::from_id(CssPropertyId::MarginLeft, left, important),
        ],
        "padding" => vec![
            Declaration::from_id(CssPropertyId::PaddingTop, top, important),
            Declaration::from_id(CssPropertyId::PaddingRight, right, important),
            Declaration::from_id(CssPropertyId::PaddingBottom, bottom, important),
            Declaration::from_id(CssPropertyId::PaddingLeft, left, important),
        ],
        _ => vec![
            decl_for_name(&format!("{prefix}-top"), top, important),
            decl_for_name(&format!("{prefix}-right"), right, important),
            decl_for_name(&format!("{prefix}-bottom"), bottom, important),
            decl_for_name(&format!("{prefix}-left"), left, important),
        ],
    }
}

/// Expands `inset: <top> <right> <bottom> <left>` box offsets shorthand.
pub(crate) fn expand_inset_shorthand(value: &Value, important: bool) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };

    let (top, right, bottom, left) = match values.len() {
        1 => (
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
        ),
        2 => (
            values[0].clone(),
            values[1].clone(),
            values[0].clone(),
            values[1].clone(),
        ),
        3 => (
            values[0].clone(),
            values[1].clone(),
            values[2].clone(),
            values[1].clone(),
        ),
        4 => (
            values[0].clone(),
            values[1].clone(),
            values[2].clone(),
            values[3].clone(),
        ),
        _ => return Vec::new(),
    };

    vec![
        Declaration::from_id(CssPropertyId::Top, top, important),
        Declaration::from_id(CssPropertyId::Right, right, important),
        Declaration::from_id(CssPropertyId::Bottom, bottom, important),
        Declaration::from_id(CssPropertyId::Left, left, important),
    ]
}

/// Expands `inset-inline: <start> <end>` logical shorthand.
pub(crate) fn expand_inset_inline_shorthand(value: &Value, important: bool) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };
    let (start, end) = match values.len() {
        1 => (values[0].clone(), values[0].clone()),
        2 => (values[0].clone(), values[1].clone()),
        _ => return Vec::new(),
    };
    vec![
        Declaration::new("inset-inline-start", start, important),
        Declaration::new("inset-inline-end", end, important),
    ]
}

/// Expands `inset-block: <start> <end>` logical shorthand.
pub(crate) fn expand_inset_block_shorthand(value: &Value, important: bool) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };
    let (start, end) = match values.len() {
        1 => (values[0].clone(), values[0].clone()),
        2 => (values[0].clone(), values[1].clone()),
        _ => return Vec::new(),
    };
    vec![
        Declaration::new("inset-block-start", start, important),
        Declaration::new("inset-block-end", end, important),
    ]
}

/// Expands border scalar properties (e.g. `border-width: 1px 2px`).
pub(crate) fn expand_four_sides_scalar(
    prefix: &str,
    suffix: &str,
    value: &Value,
    important: bool,
) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };

    let (top, right, bottom, left) = match values.len() {
        1 => (
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
        ),
        2 => (
            values[0].clone(),
            values[1].clone(),
            values[0].clone(),
            values[1].clone(),
        ),
        3 => (
            values[0].clone(),
            values[1].clone(),
            values[2].clone(),
            values[1].clone(),
        ),
        4 => (
            values[0].clone(),
            values[1].clone(),
            values[2].clone(),
            values[3].clone(),
        ),
        _ => return Vec::new(),
    };

    match (prefix, suffix) {
        ("border", "width") => vec![
            Declaration::from_id(CssPropertyId::BorderTopWidth, top, important),
            Declaration::from_id(CssPropertyId::BorderRightWidth, right, important),
            Declaration::from_id(CssPropertyId::BorderBottomWidth, bottom, important),
            Declaration::from_id(CssPropertyId::BorderLeftWidth, left, important),
        ],
        ("border", "style") => vec![
            Declaration::from_id(CssPropertyId::BorderTopStyle, top, important),
            Declaration::from_id(CssPropertyId::BorderRightStyle, right, important),
            Declaration::from_id(CssPropertyId::BorderBottomStyle, bottom, important),
            Declaration::from_id(CssPropertyId::BorderLeftStyle, left, important),
        ],
        ("border", "color") => vec![
            Declaration::from_id(CssPropertyId::BorderTopColor, top, important),
            Declaration::from_id(CssPropertyId::BorderRightColor, right, important),
            Declaration::from_id(CssPropertyId::BorderBottomColor, bottom, important),
            Declaration::from_id(CssPropertyId::BorderLeftColor, left, important),
        ],
        _ => vec![
            decl_for_name(&format!("{prefix}-top-{suffix}"), top, important),
            decl_for_name(&format!("{prefix}-right-{suffix}"), right, important),
            decl_for_name(&format!("{prefix}-bottom-{suffix}"), bottom, important),
            decl_for_name(&format!("{prefix}-left-{suffix}"), left, important),
        ],
    }
}

/// Expands 1-2 value logical inline shorthands (e.g. `padding-inline`, `margin-inline`).
pub(crate) fn expand_inline_shorthand(
    prefix: &str,
    value: &Value,
    important: bool,
) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };
    let (start, end) = match values.len() {
        1 => (values[0].clone(), values[0].clone()),
        2 => (values[0].clone(), values[1].clone()),
        _ => return Vec::new(),
    };
    vec![
        Declaration::new(format!("{prefix}-inline-start"), start, important),
        Declaration::new(format!("{prefix}-inline-end"), end, important),
    ]
}

/// Expands 1-2 value logical block shorthands (e.g. `padding-block`, `margin-block`).
pub(crate) fn expand_block_shorthand(
    prefix: &str,
    value: &Value,
    important: bool,
) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };
    let (start, end) = match values.len() {
        1 => (values[0].clone(), values[0].clone()),
        2 => (values[0].clone(), values[1].clone()),
        _ => return Vec::new(),
    };
    vec![
        Declaration::new(format!("{prefix}-block-start"), start, important),
        Declaration::new(format!("{prefix}-block-end"), end, important),
    ]
}

/// Expands 1-2 value scalar shorthands for two sides (e.g. `border-inline-width: 1px 2px`).
pub(crate) fn expand_two_sides_scalar(
    prefix: &str,
    side1: &str,
    side2: &str,
    suffix: &str,
    value: &Value,
    important: bool,
) -> Vec<Declaration> {
    let values = match value {
        Value::List(items) => items.as_slice(),
        single => std::slice::from_ref(single),
    };
    let (val1, val2) = match values.len() {
        1 => (values[0].clone(), values[0].clone()),
        2 => (values[0].clone(), values[1].clone()),
        _ => return Vec::new(),
    };
    vec![
        Declaration::new(format!("{prefix}-{side1}-{suffix}"), val1, important),
        Declaration::new(format!("{prefix}-{side2}-{suffix}"), val2, important),
    ]
}
