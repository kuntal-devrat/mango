//! CSSOM canonicalization for `<color>` specified values.
//!
//! `getPropertyValue()` must return the *serialized specified value*, not the
//! resolved computed color. For colors that means:
//!
//! * keyword colors stay keywords (`red`, `currentcolor`, `CanvasText`, ...),
//! * hex and legacy `rgb()`/`hsl()`/`hwb()` serialize as `rgb()`/`rgba()`,
//! * `lab()`/`lch()`/`oklab()`/`oklch()`/`color()` keep their canonical channel
//!   form (percentages resolved, `none` preserved),
//! * `color-mix()`, relative colors, `light-dark()` and `contrast-color()` are
//!   normalized but *not* resolved.
//!
//! This module also supplies the grammar validation used to reject invalid
//! `<color>` declarations (`color: 4`, `color: rgb(0, 0, 0 0)`, ...).

use std::borrow::Cow;

use mango_core::Color;

use super::convert::ColorSpace;
use super::format_color_css;
use super::parse::{format_num, split_commas_depth0};
use super::system::is_system_color_keyword;

/// Returns true for properties whose value grammar is a single `<color>`.
pub fn is_color_property(name: &str) -> bool {
    let p = name.trim().to_ascii_lowercase();
    // These take several colors and are validated/expanded as shorthands.
    if matches!(
        p.as_str(),
        "border-color" | "border-block-color" | "border-inline-color" | "scrollbar-color"
    ) {
        return false;
    }
    p == "color" || p.ends_with("-color")
}

/// Splits a whitespace-separated color list (e.g. `scrollbar-color`).
pub fn split_color_list(s: &str) -> Vec<String> {
    split_ws_depth0(s).into_iter().map(str::to_string).collect()
}

/// Canonicalizes a specified `<color>` value, or returns `None` when invalid.
pub fn canonical_specified_color(input: &str) -> Option<String> {
    let cleaned = strip_comments(input);
    let s = cleaned.trim();
    if s.is_empty() {
        return None;
    }
    let lower = lower_cow(s);

    // Keyword colors serialize as themselves.
    if lower == "currentcolor" || lower == "transparent" || is_system_color_keyword(&lower) {
        return Some(lower.into_owned());
    }
    if is_named_color(&lower) {
        return Some(lower.into_owned());
    }

    if s.starts_with('#') {
        let c = super::parse_color(s)?;
        return Some(format_color_css(&c));
    }

    let (name, inner) = function_parts(s)?;
    match name.as_str() {
        "color-mix" => canonical_color_mix(inner),
        "color-layers" => canonical_color_layers(inner),
        "contrast-color" => {
            let arg = inner.trim();
            if arg.is_empty() || arg.contains(',') {
                return None;
            }
            let component = canonical_color_component(arg)?;
            Some(format!("contrast-color({component})"))
        }
        "light-dark" => {
            let parts = split_commas_depth0(inner);
            if parts.len() != 2 {
                return None;
            }
            let light = canonical_color_component(&parts[0])?;
            let dark = canonical_color_component(&parts[1])?;
            Some(format!("light-dark({light}, {dark})"))
        }
        "alpha" => canonical_alpha(inner),
        "rgb" | "rgba" | "hsl" | "hsla" | "hwb" | "lab" | "lch" | "oklab" | "oklch" | "color" => {
            if find_from(inner).is_some() {
                canonical_relative(&name, inner)
            } else {
                validate_absolute_color(&name, inner)?;
                if lower_cow(s).contains("calc(")
                    && let Some(text) = canonicalize_absolute_with_calc(&name, inner)
                {
                    return Some(text);
                }
                match super::parse_color(s) {
                    Some(c) => Some(format_color_css(&c)),
                    // Values whose channels cannot be resolved yet (e.g.
                    // `calc(0 / 0)`, `calc(infinity)`) still parse; keep the
                    // normalized text so the declaration is not dropped.
                    None => Some(s.to_string()),
                }
            }
        }
        _ => None,
    }
}

/// Returns true when `input` parses as a valid `<color>` value.
pub fn is_valid_color_string(input: &str) -> bool {
    canonical_specified_color(input).is_some()
}

/// Canonicalizes a color used *inside* another color function. Keyword colors
/// are kept as written; functional colors are canonicalized.
pub fn canonical_color_component(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let lower = lower_cow(s);
    if lower == "currentcolor"
        || lower == "transparent"
        || is_named_color(&lower)
        || is_system_color_keyword(&lower)
    {
        return Some(lower.into_owned());
    }
    // Substitution functions are resolved at computed-value time.
    if (lower.starts_with("var(") || lower.starts_with("env(")) && is_balanced_any(s) {
        return Some(s.to_string());
    }
    canonical_specified_color(s)
}

fn is_balanced_any(s: &str) -> bool {
    let Some(open) = s.find('(') else {
        return false;
    };
    if !s.ends_with(')') || open == 0 {
        return false;
    }
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Removes CSS comments (`/* ... */`) that are allowed between tokens.
fn strip_comments(s: &str) -> String {
    if !s.contains("/*") {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
        out.push(' ');
    }
    out.push_str(rest);
    out
}

fn lower_cow(s: &str) -> Cow<'_, str> {
    if s.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(s.to_ascii_lowercase())
    } else {
        Cow::Borrowed(s)
    }
}

fn is_named_color(name: &str) -> bool {
    Color::from_named(name).is_some()
}

/// Splits `name(inner)` into a lowercase function name and its inner text.
fn function_parts(s: &str) -> Option<(String, &str)> {
    let open = s.find('(')?;
    if !s.ends_with(')') {
        return None;
    }
    let name = s[..open].trim().to_ascii_lowercase();
    if name.is_empty() || name.contains(char::is_whitespace) {
        return None;
    }
    Some((name, &s[open + 1..s.len() - 1]))
}

fn is_math_function(name: &str) -> bool {
    matches!(
        name,
        "calc"
            | "min"
            | "max"
            | "clamp"
            | "round"
            | "mod"
            | "rem"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
            | "abs"
            | "sign"
            | "sqrt"
            | "pow"
            | "hypot"
            | "log"
            | "exp"
            | "calc-size"
            | "anchor"
            | "anchor-size"
    )
}

fn is_balanced_function(t: &str) -> bool {
    let Some(open) = t.find('(') else {
        return false;
    };
    let name = t[..open].trim().to_ascii_lowercase();
    if !is_math_function(&name) || !t.ends_with(')') {
        return false;
    }
    let mut depth = 0i32;
    for ch in t.chars() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

fn is_number_token(t: &str) -> bool {
    let t = t.trim();
    if t.is_empty() {
        return false;
    }
    let body = t
        .strip_prefix('-')
        .or_else(|| t.strip_prefix('+'))
        .unwrap_or(t);
    if body.is_empty() {
        return false;
    }
    let mut digits = false;
    let mut dots = 0;
    for ch in body.chars() {
        match ch {
            '0'..='9' => digits = true,
            '.' => dots += 1,
            'e' | 'E' => {}
            _ => return false,
        }
    }
    digits && dots <= 1
}

fn is_percent_token(t: &str) -> bool {
    t.trim()
        .strip_suffix('%')
        .map(is_number_token)
        .unwrap_or(false)
}

fn is_angle_token(t: &str) -> bool {
    let t = t.trim();
    for unit in ["deg", "grad", "rad", "turn"] {
        if let Some(num) = t.strip_suffix(unit)
            && is_number_token(num)
        {
            return true;
        }
    }
    false
}

/// Adds the leading zero CSS serialization requires (`.5` -> `0.5`).
fn normalize_number_text(t: &str) -> String {
    let t = t.trim();
    let (sign, body) = if let Some(rest) = t.strip_prefix('-') {
        ("-", rest)
    } else if let Some(rest) = t.strip_prefix('+') {
        ("", rest)
    } else {
        ("", t)
    };
    if body.starts_with('.') {
        format!("{sign}0{body}")
    } else {
        format!("{sign}{body}")
    }
}

fn is_channel_name(s: &str) -> bool {
    matches!(
        s.to_ascii_lowercase().as_str(),
        "r" | "g" | "b" | "h" | "s" | "l" | "w" | "c" | "x" | "y" | "z" | "a" | "alpha"
    )
}

/// Splits a calc() body on top-level `+`/`-`, returning (sign, term) pairs.
fn split_calc_terms(body: &str) -> Option<Vec<(char, &str)>> {
    let bytes = body.as_bytes();
    let mut terms = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut sign = '+';
    for (i, c) in body.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '+' | '-' if depth == 0 && i > 0 => {
                let prev = bytes[..i]
                    .iter()
                    .rev()
                    .find(|b| !b.is_ascii_whitespace())
                    .copied();
                if matches!(prev, Some(b'+' | b'-' | b'*' | b'/')) {
                    continue;
                }
                let term = body[start..i].trim();
                if term.is_empty() {
                    return None;
                }
                terms.push((sign, term));
                sign = c;
                start = i + 1;
            }
            _ => {}
        }
    }
    let term = body[start..].trim();
    if term.is_empty() {
        return None;
    }
    terms.push((sign, term));
    Some(terms)
}

fn reorder_product(term: &str) -> (String, bool) {
    let t = term.trim();
    // Find a single top-level `*`.
    let mut depth = 0i32;
    let mut star = None;
    for (i, c) in t.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '*' if depth == 0 => {
                if star.is_some() {
                    return (t.to_string(), false);
                }
                star = Some(i);
            }
            _ => {}
        }
    }
    if let Some(pos) = star {
        let lhs = t[..pos].trim();
        let rhs = t[pos + 1..].trim();
        if is_channel_name(lhs) && is_number_token(rhs) {
            return (format!("{} * {lhs}", normalize_number_text(rhs)), true);
        }
        return (t.to_string(), false);
    }
    // `a / 3` serializes as `0.333333 * a`.
    let mut depth = 0i32;
    let mut slash = None;
    for (i, c) in t.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '/' if depth == 0 => {
                if slash.is_some() {
                    return (t.to_string(), false);
                }
                slash = Some(i);
            }
            _ => {}
        }
    }
    if let Some(pos) = slash {
        let lhs = t[..pos].trim();
        let rhs = t[pos + 1..].trim();
        if is_channel_name(lhs) && is_number_token(rhs) {
            let n: f32 = rhs.parse().unwrap_or(1.0);
            if n != 0.0 {
                let recip = (1.0 / n * 1_000_000.0).round() / 1_000_000.0;
                return (format!("{} * {lhs}", format_num(recip)), true);
            }
        }
    }
    (t.to_string(), false)
}

/// Canonicalizes a calc() channel expression in a relative color: scalar
/// operands are serialized before channel operands and products inside a sum
/// are parenthesized, matching CSSOM.
fn canonical_relative_calc(t: &str) -> Option<String> {
    let body = strip_calc(t)?;
    let terms = split_calc_terms(body.trim())?;
    let mut reordered: Vec<(char, String, bool)> = terms
        .iter()
        .map(|(s, term)| {
            let (txt, changed) = reorder_product(term);
            (*s, txt, changed)
        })
        .collect();
    // Numeric constants lead the sum (`l - 20` -> `-20 + l`).
    reordered.sort_by_key(|(_, txt, changed)| {
        let numeric = !*changed && is_number_token(txt);
        !numeric
    });
    for (sign, txt, _) in reordered.iter_mut() {
        if *sign == '-' && is_number_token(txt) {
            *txt = format!("-{txt}");
            *sign = '+';
        }
    }
    let multi = reordered.len() > 1;
    let mut out = String::from("calc(");
    for (i, (sign, txt, changed)) in reordered.iter().enumerate() {
        if i == 0 {
            if *sign == '-' {
                out.push('-');
            }
        } else {
            out.push(' ');
            out.push(*sign);
            out.push(' ');
        }
        if multi && *changed {
            out.push('(');
            out.push_str(txt);
            out.push(')');
        } else {
            out.push_str(txt);
        }
    }
    out.push(')');
    Some(out)
}

fn normalize_channel_text(t: &str) -> String {
    let t = t.trim();
    if let Some(c) = canonical_relative_calc(t) {
        return c;
    }
    if is_number_token(t) {
        normalize_number_text(t)
    } else if is_percent_token(t) {
        normalize_number_text(t.trim_end_matches('%')) + "%"
    } else if is_angle_token(t) {
        let unit_len = if t.ends_with("deg") {
            3
        } else if t.ends_with("grad") {
            4
        } else if t.ends_with("rad") {
            3
        } else {
            4
        };
        let (num, unit) = t.split_at(t.len() - unit_len);
        normalize_number_text(num) + unit
    } else {
        t.to_string()
    }
}

fn valid_channel(t: &str, allow_angle: bool, allowed_names: &[&str]) -> bool {
    let t = t.trim();
    if t.is_empty() {
        return false;
    }
    if t.eq_ignore_ascii_case("none") {
        return true;
    }
    if allowed_names.iter().any(|n| t.eq_ignore_ascii_case(n)) {
        return true;
    }
    is_number_token(t)
        || is_percent_token(t)
        || (allow_angle && is_angle_token(t))
        || is_balanced_function(t)
}

fn valid_alpha(t: &str) -> bool {
    valid_channel(
        t,
        false,
        &[
            "alpha", "r", "g", "b", "a", "h", "s", "l", "w", "c", "x", "y", "z",
        ],
    ) || is_balanced_any(t)
}

/// Absolute color functions do not accept channel keywords as alpha, but do
/// accept substitution/math functions.
fn valid_absolute_alpha(t: &str) -> bool {
    valid_channel(t, false, &[]) || is_balanced_any(t)
}

/// Splits on top-level ASCII whitespace.
fn split_ws_depth0(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = None;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            _ if depth == 0 && c.is_ascii_whitespace() => {
                if let Some(st) = start.take() {
                    out.push(&s[st..i]);
                }
                continue;
            }
            _ => {}
        }
        if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(st) = start {
        out.push(&s[st..]);
    }
    out
}

/// Splits channels from a top-level `/ alpha` suffix.
fn split_slash_depth0(s: &str) -> (&str, Option<&str>) {
    let mut depth = 0i32;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            '/' if depth == 0 => return (s[..i].trim(), Some(s[i + 1..].trim())),
            _ => {}
        }
    }
    (s.trim(), None)
}

/// Returns the text after a leading top-level `from ` keyword.
fn find_from(inner: &str) -> Option<&str> {
    let t = inner.trim_start();
    if t.len() >= 5 && t[..5].eq_ignore_ascii_case("from ") {
        Some(t[5..].trim_start())
    } else {
        None
    }
}

/// Splits the origin color from the trailing channel list.
fn split_origin(rest: &str) -> Option<(&str, &str)> {
    let rest = rest.trim_start();
    if rest.is_empty() {
        return None;
    }
    if let Some(open) = rest.find('(') {
        // The origin must start with its function name.
        if open > 0 && !rest[..open].contains(char::is_whitespace) {
            let mut depth = 0i32;
            for (i, c) in rest.char_indices().skip(open) {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            let origin = &rest[..=i];
                            return Some((origin, rest[i + 1..].trim()));
                        }
                    }
                    _ => {}
                }
            }
            return None;
        }
    }
    let (origin, tail) = rest.split_once(char::is_whitespace)?;
    Some((origin, tail.trim()))
}

// ---------------------------------------------------------------------------
// Absolute color functions
// ---------------------------------------------------------------------------

fn validate_absolute_color(name: &str, inner: &str) -> Option<()> {
    let (channels_text, alpha) = split_slash_depth0(inner);

    // Legacy comma syntax: rgb(), rgba(), hsl(), hsla().
    if channels_text.contains(',') {
        if !matches!(name, "rgb" | "rgba" | "hsl" | "hsla") {
            return None;
        }
        let parts = split_commas_depth0(channels_text);
        if !(parts.len() == 3 || (parts.len() == 4 && alpha.is_none())) {
            return None;
        }
        let hue_fn = matches!(name, "hsl" | "hsla");
        for (i, p) in parts.iter().enumerate() {
            let is_alpha = i == 3;
            if is_alpha {
                if !(is_number_token(p) || is_percent_token(p) || is_balanced_any(p)) {
                    return None;
                }
            } else if p.eq_ignore_ascii_case("none") || !valid_channel(p, hue_fn && i == 0, &[]) {
                return None;
            }
        }
        return if alpha.is_some() { None } else { Some(()) };
    }

    let tokens = split_ws_depth0(channels_text);
    if tokens.is_empty() {
        return None;
    }

    if name == "color" {
        let space = tokens[0];
        ColorSpace::parse(space)?;
        if tokens.len() != 4 {
            return None;
        }
        if !tokens[1..].iter().all(|t| valid_channel(t, false, &[])) {
            return None;
        }
        return match alpha {
            Some(a) if !valid_absolute_alpha(a) => None,
            _ => Some(()),
        };
    }

    if tokens.len() != 3 {
        return None;
    }
    let (hue_index, allow_angle): (Option<usize>, bool) = match name {
        "hsl" | "hsla" | "hwb" => (Some(0), true),
        "lch" | "oklch" => (Some(2), true),
        _ => (None, false),
    };
    for (i, t) in tokens.iter().enumerate() {
        let _ = hue_index;
        if !valid_channel(t, allow_angle && Some(i) == hue_index, &[]) {
            return None;
        }
    }
    match alpha {
        Some(a) if !valid_absolute_alpha(a) => None,
        _ => Some(()),
    }
}

/// Evaluates a `calc()` body, keeping a single percentage unit.
fn eval_calc_body(body: &str) -> Option<String> {
    let lower = body.to_ascii_lowercase();
    if lower.contains("var(")
        || lower.contains("sign(")
        || lower.contains("sibling-")
        || lower.contains("env(")
        || lower.contains("anchor")
    {
        return None;
    }
    let has_pct = lower.contains('%');
    // Division by literal zero yields NaN in CSS math rather than a parse error.
    let compact: String = body.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if compact.ends_with("/0") || compact.ends_with("/0.0") {
        return Some("NaN".to_string());
    }
    let mut parser = super::parse::MathParser::new(body, &[], 100.0);
    let v = parser.parse_expr()?.val;
    if v.is_nan() {
        return Some("NaN".to_string());
    }
    if v.is_infinite() {
        return Some(if v < 0.0 { "-infinity" } else { "infinity" }.to_string());
    }
    let mut s = format_num(v);
    if has_pct {
        s.push('%');
    }
    Some(s)
}

fn strip_calc(t: &str) -> Option<&str> {
    let t = t.trim();
    if t.len() > 5
        && t[..4].eq_ignore_ascii_case("calc")
        && t.ends_with(')')
        && t.as_bytes().get(4) == Some(&b'(')
    {
        Some(&t[5..t.len() - 1])
    } else {
        None
    }
}

fn clamp_number_text(t: &str, lo: f64, hi: f64) -> String {
    let v: f64 = t.trim().parse().unwrap_or(0.0);
    format_num(v.clamp(lo, hi) as f32)
}

/// Canonicalizes one non-calc channel of an absolute color function.
fn canonical_plain_channel(name: &str, space: Option<ColorSpace>, idx: usize, t: &str) -> String {
    let t = t.trim();
    if t.eq_ignore_ascii_case("none") {
        return "none".to_string();
    }
    let is_pct = is_percent_token(t);
    let num = if is_pct {
        t.trim_end_matches('%').parse::<f32>().unwrap_or(0.0)
    } else {
        t.parse::<f32>().unwrap_or(0.0)
    };
    let hue_channel = matches!(name, "hsl" | "hsla" | "hwb") && idx == 0
        || matches!(name, "lch" | "oklch") && idx == 2;
    if hue_channel {
        let deg = if is_angle_token(t) {
            let lower = t.to_ascii_lowercase();
            let n: f32 = t
                .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                .parse()
                .unwrap_or(0.0);
            if lower.ends_with("rad") {
                n.to_degrees()
            } else if lower.ends_with("grad") {
                n * 0.9
            } else if lower.ends_with("turn") {
                n * 360.0
            } else {
                n
            }
        } else if is_pct {
            num * 3.6
        } else {
            num
        };
        return format_num((deg % 360.0 + 360.0) % 360.0);
    }
    match name {
        "lab" => match idx {
            0 => clamp_number_text(&num.to_string(), 0.0, 100.0),
            _ if is_pct => format_num(num * 1.25),
            _ => format_num(num),
        },
        "lch" => match idx {
            0 => clamp_number_text(&num.to_string(), 0.0, 100.0),
            1 if is_pct => format_num(num * 1.5),
            1 => format_num(num.max(0.0)),
            _ => format_num(num),
        },
        "oklab" => match idx {
            0 => clamp_number_text(&num.to_string(), 0.0, 1.0),
            _ if is_pct => format_num(num * 0.004),
            _ => format_num(num),
        },
        "oklch" => match idx {
            0 => clamp_number_text(&num.to_string(), 0.0, 1.0),
            1 if is_pct => format_num(num * 0.004),
            1 => format_num(num.max(0.0)),
            _ => format_num(num),
        },
        "rgb" | "rgba" => {
            let v = if is_pct { num * 2.55 } else { num };
            clamp_number_text(&v.to_string(), 0.0, 255.0)
        }
        "hsl" | "hsla" | "hwb" => {
            if is_pct {
                format!("{}%", format_num(num))
            } else {
                format_num(num)
            }
        }
        _ => {
            // color(<space> ...): channel values are 0..1, percentages /100.
            let _ = space;
            if is_pct {
                format_num(num / 100.0)
            } else {
                format_num(num)
            }
        }
    }
}

fn canonicalize_absolute_with_calc(name: &str, inner: &str) -> Option<String> {
    let (channels_text, alpha) = split_slash_depth0(inner);
    if channels_text.contains(',') {
        return None;
    }
    let tokens = split_ws_depth0(channels_text);
    let mut space = None;
    let mut start = 0;
    if name == "color" {
        space = ColorSpace::parse(tokens.first()?);
        start = 1;
    }
    let channel_tokens = &tokens[start..];
    if channel_tokens.len() != 3 {
        return None;
    }

    let canonical_channel = |idx: usize, t: &str| -> String {
        if let Some(body) = strip_calc(t) {
            match eval_calc_body(body) {
                Some(v) => format!("calc({v})"),
                None => format!("calc({})", body.trim()),
            }
        } else {
            canonical_plain_channel(name, space, idx, t)
        }
    };

    let mut out = String::from(name);
    out.push('(');
    if name == "color" {
        out.push_str(&tokens[0].to_ascii_lowercase());
    }
    for (i, t) in channel_tokens.iter().enumerate() {
        if i > 0 || name == "color" {
            out.push(' ');
        }
        out.push_str(&canonical_channel(i, t));
    }
    if let Some(a) = alpha {
        out.push_str(" / ");
        if let Some(body) = strip_calc(a) {
            match eval_calc_body(body) {
                Some(v) => out.push_str(&format!("calc({v})")),
                None => out.push_str(&format!("calc({})", body.trim())),
            }
        } else if is_percent_token(a) {
            let n: f32 = a.trim_end_matches('%').parse().unwrap_or(0.0) / 100.0;
            out.push_str(&format_num(n.clamp(0.0, 1.0)));
        } else {
            let n: f32 = a.parse().unwrap_or(0.0);
            out.push_str(&format_num(n.clamp(0.0, 1.0)));
        }
    }
    out.push(')');
    Some(out)
}

// ---------------------------------------------------------------------------
// Relative colors
// ---------------------------------------------------------------------------

fn canonical_relative(name: &str, inner: &str) -> Option<String> {
    let after_from = find_from(inner)?;
    let (origin, channels_text) = split_origin(after_from)?;
    if channels_text.is_empty() {
        return None;
    }
    let (channels, alpha) = split_slash_depth0(channels_text);
    let tokens = split_ws_depth0(channels);
    if tokens.is_empty() {
        return None;
    }

    let canonical_name = match name {
        "rgba" => "rgb",
        "hsla" => "hsl",
        other => other,
    };

    let (allowed, hue_index, space_prefix) = match canonical_name {
        "rgb" | "hsl" | "hwb" | "lab" | "lch" | "oklab" | "oklch" | "color" => {
            let (names, hue): (&[&str], Option<usize>) = match canonical_name {
                "rgb" => (&["r", "g", "b"], None),
                "hsl" => (&["h", "s", "l"], Some(0)),
                "hwb" => (&["h", "w", "b"], Some(0)),
                "lab" | "oklab" => (&["l", "a", "b"], None),
                "lch" | "oklch" => (&["l", "c", "h"], Some(2)),
                _ => (&["r", "g", "b"], None),
            };
            (names, hue, canonical_name == "color")
        }
        _ => return None,
    };

    let channel_tokens = if space_prefix {
        // color(from <c> <space> a b c)
        if tokens.len() != 4 {
            return None;
        }
        let space = ColorSpace::parse(tokens[0])?;
        if matches!(space, ColorSpace::XyzD65 | ColorSpace::XyzD50) {
            let xyz_names = ["x", "y", "z", "alpha"];
            for (i, t) in tokens[1..].iter().enumerate() {
                if !valid_channel(t, false, &xyz_names) {
                    return None;
                }
                let _ = i;
            }
            // Skip the generic channel loop below for xyz spaces.
            let origin_canon = canonical_color_component(origin)?;
            let mut out = format!(
                "color(from {origin_canon} {}",
                tokens[0].to_ascii_lowercase()
            );
            for t in &tokens[1..] {
                out.push(' ');
                out.push_str(&normalize_channel_text(t));
            }
            if let Some(a) = alpha {
                if !valid_alpha(a) {
                    return None;
                }
                out.push_str(" / ");
                out.push_str(&normalize_channel_text(a));
            }
            out.push(')');
            return Some(out);
        }
        &tokens[1..]
    } else {
        if tokens.len() != 3 {
            return None;
        }
        &tokens[..]
    };

    // Relative-color channel expressions may reference any *channel of this
    // color function* (plus `alpha`) in any slot: `rgb(from c b alpha r / g)`
    // is valid, `rgb(from c l g b)` is not.
    let mut channel_names = allowed.to_vec();
    channel_names.push("alpha");
    for (i, t) in channel_tokens.iter().enumerate() {
        if !valid_channel(t, hue_index == Some(i), &channel_names) {
            return None;
        }
    }
    if let Some(a) = alpha
        && !valid_alpha(a)
    {
        return None;
    }

    let origin_canon = canonical_color_component(origin)?;
    let mut out = format!("{canonical_name}(from {origin_canon}");
    if space_prefix {
        out.push(' ');
        out.push_str(&tokens[0].to_ascii_lowercase());
    }
    for t in channel_tokens {
        out.push(' ');
        out.push_str(&normalize_channel_text(t));
    }
    if let Some(a) = alpha {
        out.push_str(" / ");
        out.push_str(&normalize_channel_text(a));
    }
    out.push(')');
    Some(out)
}

// ---------------------------------------------------------------------------
// color-mix()
// ---------------------------------------------------------------------------

fn parse_pct_expr(s: &str) -> Option<f32> {
    let t = s.trim();
    if let Some(n) = t.strip_suffix('%')
        && is_number_token(n)
    {
        return n.trim().parse::<f32>().ok();
    }
    if is_balanced_function(t) {
        let open = t.find('(')?;
        if let Some(n) = t[open + 1..].trim_end_matches(')').trim().strip_suffix('%')
            && is_number_token(n)
        {
            return n.trim().parse::<f32>().ok();
        }
    }
    None
}

/// Extracts `<color> [<percentage>]` or `[<percentage>] <color>`.
fn split_color_and_pct(part: &str) -> Option<(String, Option<String>)> {
    let part = part.trim();
    if part.is_empty() {
        return None;
    }
    let tokens = split_ws_depth0(part);
    match tokens.len() {
        1 => Some((part.to_string(), None)),
        2 => {
            if is_percent_token(tokens[0]) || is_balanced_function(tokens[0]) {
                Some((tokens[1].to_string(), Some(tokens[0].to_string())))
            } else if is_percent_token(tokens[1]) || is_balanced_function(tokens[1]) {
                Some((tokens[0].to_string(), Some(tokens[1].to_string())))
            } else {
                None
            }
        }
        _ => {
            // The color itself is a function with spaces only inside parens, so
            // more than two top-level tokens cannot be a valid mix argument.
            None
        }
    }
}

fn format_pct(n: f32) -> String {
    format!("{}%", format_num(n))
}

fn canonical_color_mix(inner: &str) -> Option<String> {
    let parts = split_commas_depth0(inner);
    if parts.len() < 2 {
        return None;
    }

    let first = parts[0].trim();
    let first_lower = first.to_ascii_lowercase();
    let (space, hue_method, color_parts, explicit_space) =
        if let Some(in_rest) = first_lower.strip_prefix("in ") {
            let words = split_ws_depth0(in_rest);
            if words.is_empty() {
                return None;
            }
            let space = ColorSpace::parse(words[0])?;
            let hue_method = match &words[1..] {
                [] => None,
                [h] if h.eq_ignore_ascii_case("hue") => None,
                [m, h] if h.eq_ignore_ascii_case("hue") => {
                    let m = m.to_ascii_lowercase();
                    if !matches!(
                        m.as_str(),
                        "shorter" | "longer" | "increasing" | "decreasing"
                    ) {
                        return None;
                    }
                    if m == "shorter" { None } else { Some(m) }
                }
                _ => return None,
            };
            (space, hue_method, &parts[1..], true)
        } else {
            // Per CSS Color 5 the default interpolation space is oklab, which is
            // omitted from the canonical serialization.
            (ColorSpace::Oklab, None, &parts[..], false)
        };

    let mut entries: Vec<(String, Option<String>)> = Vec::new();
    for part in color_parts {
        let (color, pct) = split_color_and_pct(part)?;
        if let Some(p) = &pct {
            if let Some(n) = parse_pct_expr(p)
                && !(0.0..=100.0).contains(&n)
            {
                return None;
            }
        }
        if let Some(p) = &pct
            && !is_percent_token(p)
            && !is_balanced_function(p)
        {
            return None;
        }
        let color = canonical_color_component(&color)?;
        entries.push((color, pct.map(|p| p.trim().to_string())));
    }
    if entries.is_empty() {
        return None;
    }
    let mut header = String::new();
    if explicit_space {
        header.push_str("in ");
        header.push_str(space.name());
    }
    if let Some(m) = &hue_method {
        if !header.is_empty() {
            header.push(' ');
        }
        header.push_str(m);
        header.push_str(" hue");
    }
    if entries.len() == 1 {
        let (color, pct) = &entries[0];
        return Some(match pct {
            Some(p) => format!("color-mix({header}, {color} {p})"),
            None => format!("color-mix({header}, {color})"),
        });
    }

    // Fill in the omitted percentage of a two-color mix.
    if entries.len() == 2 {
        match (&entries[0].1, &entries[1].1) {
            (None, None) => {}
            (Some(p), None) | (None, Some(p)) => {
                if is_percent_token(p)
                    && let Some(n) = parse_pct_expr(p)
                {
                    if (n - 50.0).abs() < 1e-6 {
                        entries[0].1 = None;
                        entries[1].1 = None;
                    } else if entries[0].1.is_some() {
                        entries[0].1 = Some(format_pct(n));
                        entries[1].1 = Some(format_pct(100.0 - n));
                    } else {
                        entries[0].1 = Some(format_pct(100.0 - n));
                        entries[1].1 = Some(format_pct(n));
                    }
                }
            }
            (Some(_), Some(_)) => {}
        }
    }

    let mut body = String::new();
    for (i, (color, pct)) in entries.into_iter().enumerate() {
        if i > 0 {
            body.push_str(", ");
        }
        body.push_str(&color);
        if let Some(p) = pct {
            body.push(' ');
            body.push_str(&p);
        }
    }
    let out = if header.is_empty() {
        format!("color-mix({body})")
    } else {
        format!("color-mix({header}, {body})")
    };
    Some(out)
}

// ---------------------------------------------------------------------------
// color-layers()
// ---------------------------------------------------------------------------

const BLEND_MODES: &[&str] = &[
    "normal",
    "multiply",
    "screen",
    "overlay",
    "darken",
    "lighten",
    "color-dodge",
    "color-burn",
    "hard-light",
    "soft-light",
    "difference",
    "exclusion",
    "hue",
    "saturation",
    "color",
    "luminosity",
];

fn canonical_color_layers(inner: &str) -> Option<String> {
    let parts = split_commas_depth0(inner);
    if parts.is_empty() {
        return None;
    }
    let mut idx = 0;
    let mut mode: Option<String> = None;
    let first = parts[0].trim();
    let first_lower = first.to_ascii_lowercase();
    if parts.len() > 1 && BLEND_MODES.contains(&first_lower.as_str()) {
        mode = Some(first_lower);
        idx = 1;
    }

    let mut colors = Vec::new();
    for part in &parts[idx..] {
        let c = canonical_color_component(part)?;
        colors.push(c);
    }
    if colors.is_empty() {
        return None;
    }

    let mut out = String::from("color-layers(");
    if let Some(m) = mode
        && m != "normal"
    {
        out.push_str(&m);
        out.push_str(", ");
    }
    out.push_str(&colors.join(", "));
    out.push(')');
    Some(out)
}

// ---------------------------------------------------------------------------
// alpha() and light-dark()
// ---------------------------------------------------------------------------

fn canonical_alpha(inner: &str) -> Option<String> {
    let after_from = find_from(inner)?;
    let (origin, rest) = split_origin(after_from)?;
    let rest = rest.trim();
    let (_, alpha) = if let Some(r) = rest.strip_prefix('/') {
        ("", Some(r.trim()))
    } else {
        split_slash_depth0(rest)
    };
    let alpha = alpha?;
    if alpha.is_empty() || !valid_alpha(alpha) {
        return None;
    }
    let origin = canonical_color_component(origin)?;
    Some(format!(
        "alpha(from {origin} / {})",
        normalize_channel_text(alpha)
    ))
}

/// Parses `light-dark(<light>, <dark>)` and returns the light-scheme color.
pub(crate) fn resolve_light_dark(inner: &str) -> Option<Color> {
    let parts = split_commas_depth0(inner);
    if parts.len() != 2 {
        return None;
    }
    super::parse_color(&parts[0])
}

/// Parses `alpha(from <color> / <alpha>)` for a resolvable origin color.
pub(crate) fn resolve_alpha(inner: &str) -> Option<Color> {
    let after_from = find_from(inner)?;
    let (origin, rest) = split_origin(after_from)?;
    let rest = rest.trim();
    let alpha_text = rest.strip_prefix('/')?.trim();
    let origin_color = super::parse_color(origin)?;
    let alpha = if alpha_text.eq_ignore_ascii_case("alpha") {
        origin_color.a as f32 / 255.0
    } else if alpha_text.eq_ignore_ascii_case("none") {
        0.0
    } else if let Some(n) = parse_pct_expr(alpha_text) {
        n / 100.0
    } else if is_number_token(alpha_text) {
        alpha_text.parse::<f32>().ok()?
    } else {
        return None;
    };
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    // The computed value of alpha() serializes in sRGB with the resolved alpha.
    let ch = |v: u8| format_num(v as f32 / 255.0);
    let clamped_alpha = alpha.clamp(0.0, 1.0);
    let alpha_suffix = if alpha_text.eq_ignore_ascii_case("none") {
        " / none".to_string()
    } else if (clamped_alpha - 1.0).abs() < 1e-4 {
        String::new()
    } else {
        format!(" / {}", format_num(clamped_alpha))
    };
    let canonical = format!(
        "color(srgb {} {} {}{alpha_suffix})",
        ch(origin_color.r),
        ch(origin_color.g),
        ch(origin_color.b)
    );
    let id = super::pool::intern_color_string(&canonical);
    Some(
        Color::rgba(origin_color.r, origin_color.g, origin_color.b, a)
            .with_wide(true)
            .with_custom_id(id),
    )
}

/// Parses `contrast-color(<color>)` and returns black or white, whichever has
/// the higher contrast ratio against the origin color.
pub(crate) fn resolve_contrast_color(inner: &str) -> Option<Color> {
    let arg = inner.trim();
    if arg.is_empty() || arg.contains(',') {
        return None;
    }
    let origin = super::parse_color(arg)?;
    let black = Color::rgb(0, 0, 0);
    let white = Color::rgb(255, 255, 255);
    if black.contrast_ratio(origin) >= white.contrast_ratio(origin) {
        Some(black)
    } else {
        Some(white)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_legacy_and_modern_colors() {
        assert_eq!(canonical_specified_color("red").as_deref(), Some("red"));
        assert_eq!(
            canonical_specified_color("#234").as_deref(),
            Some("rgb(34, 51, 68)")
        );
        assert_eq!(
            canonical_specified_color("hsl(120 30% 50%)").as_deref(),
            Some("rgb(89, 166, 89)")
        );
        assert_eq!(
            canonical_specified_color("lab(50% 50% -20%)").as_deref(),
            Some("lab(50 62.5 -25)")
        );
        assert_eq!(
            canonical_specified_color("oklab(1 0 0)").as_deref(),
            Some("oklab(1 0 0)")
        );
    }

    #[test]
    fn rejects_invalid_colors() {
        for bad in [
            "4",
            "auto",
            "top",
            "current-Color",
            "rgb(0, 0, 0, 0 0)",
            "lab(0% 0 0 1)",
            "color(srgb 0 0 0 0)",
            "rgb(none, none, none)",
            "#ggg",
        ] {
            assert!(
                canonical_specified_color(bad).is_none(),
                "{bad} should be invalid"
            );
        }
    }

    #[test]
    fn canonicalizes_color_mix_without_resolving() {
        assert_eq!(
            canonical_specified_color("color-mix(in srgb, 70% red, 50% blue)").as_deref(),
            Some("color-mix(in srgb, red 70%, blue 50%)")
        );
        assert_eq!(
            canonical_specified_color("color-mix(in hsl, red 50%, blue)").as_deref(),
            Some("color-mix(in hsl, red, blue)")
        );
        assert_eq!(
            canonical_specified_color("color-mix(in hsl, red 25%, blue)").as_deref(),
            Some("color-mix(in hsl, red 25%, blue 75%)")
        );
        assert_eq!(
            canonical_specified_color("color-mix(in hsl shorter hue, red, blue)").as_deref(),
            Some("color-mix(in hsl, red, blue)")
        );
    }

    #[test]
    fn canonicalizes_relative_colors() {
        assert_eq!(
            canonical_specified_color("rgb(from rgb(20%, 40%, 60%, 80%) r g b / alpha)").as_deref(),
            Some("rgb(from rgba(51, 102, 153, 0.8) r g b / alpha)")
        );
        assert_eq!(
            canonical_specified_color("rgba(from rebeccapurple r g b / .25)").as_deref(),
            Some("rgb(from rebeccapurple r g b / 0.25)")
        );
        assert!(canonical_specified_color("rgb(from red r 10deg b)").is_none());
    }

    #[test]
    fn canonicalizes_calc_channels() {
        assert_eq!(
            canonical_specified_color("lab(calc(50 * 3) calc(0.5 - 1) calc(1.5) / calc(-0.5 + 1))")
                .as_deref(),
            Some("lab(calc(150) calc(-0.5) calc(1.5) / calc(0.5))")
        );
        assert_eq!(
            canonical_specified_color("color(srgb calc(50% * 3) calc(-150% / 3) calc(50%))")
                .as_deref(),
            Some("color(srgb calc(150%) calc(-50%) calc(50%))")
        );
        assert_eq!(
            canonical_specified_color("lab(200 calc(50%) 0.5)").as_deref(),
            Some("lab(100 calc(50%) 0.5)")
        );
        assert_eq!(
            canonical_specified_color("hwb(calc(0 / 0) 20% 10%)").as_deref(),
            Some("hwb(calc(NaN) 20% 10%)")
        );
    }

    #[test]
    fn strips_comments_and_accepts_single_color_mix() {
        assert_eq!(
            canonical_specified_color("rgb(/* R */0, /* G */51, /* B */255)").as_deref(),
            Some("rgb(0, 51, 255)")
        );
        assert_eq!(
            canonical_specified_color("color-mix(in srgb, red)").as_deref(),
            Some("color-mix(in srgb, red)")
        );
    }

    #[test]
    fn wide_gamut_colors_have_an_opaque_render_fallback() {
        for input in [
            "lab(50 40 30)",
            "oklch(0.6 0.2 250)",
            "color(display-p3 1 0 0)",
        ] {
            let color =
                super::super::parse_color(input).unwrap_or_else(|| panic!("{input} should parse"));
            assert_eq!(color.a, 255, "{input} should be opaque");
            assert!(
                color.r != 0 || color.g != 0 || color.b != 0,
                "{input} must not fall back to transparent black"
            );
        }
    }

    #[test]
    fn canonicalizes_system_colors_and_light_dark() {
        assert_eq!(
            canonical_specified_color("ActiveText").as_deref(),
            Some("activetext")
        );
        assert_eq!(
            canonical_specified_color("light-dark(black, white)").as_deref(),
            Some("light-dark(black, white)")
        );
        assert_eq!(
            canonical_specified_color("contrast-color(white)").as_deref(),
            Some("contrast-color(white)")
        );
    }
}
