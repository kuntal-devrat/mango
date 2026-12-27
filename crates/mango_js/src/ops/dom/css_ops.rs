//! CSS Deno ops: declaration validation, shorthand expansion, and supports checking.

use crate::op_compat::OpState;

/// Validates and parses a CSS declaration (property + value).
///
/// Returns `None` if the value is invalid for the property under W3C CSS grammar.
/// Returns `Some(Vec<(name, value)>)` with the expanded longhands and canonical string representations.
pub fn op_mango_css_parse_declaration(
    prop: String,
    value: String,
) -> Option<Vec<(String, String)>> {
    let p = prop.trim().to_ascii_lowercase();
    let v = value.trim();

    // Custom properties: accept any non-empty value
    if p.starts_with("--") {
        if v.is_empty() {
            return None;
        }
        return Some(vec![(prop, value)]);
    }

    if !mango_css::properties::is_supported_property(&p) {
        return None;
    }

    let specified = strip_important(v);

    // Colors are canonicalized per CSSOM "serialize a CSS value". Keyword
    // colors stay keywords, legacy/hsl colors become rgb(), and Color 4/5
    // functions keep their canonical function form.
    if mango_css::values::color::is_color_property(&p) {
        if p == "scrollbar-color" {
            if specified.eq_ignore_ascii_case("auto") {
                return Some(vec![(p, "auto".to_string())]);
            }
            let mut out = Vec::new();
            for part in mango_css::values::color::split_color_list(&specified) {
                out.push(mango_css::values::color::canonical_specified_color(&part)?);
            }
            if out.is_empty() || out.len() > 2 {
                return None;
            }
            return Some(vec![(p, out.join(" "))]);
        }
        let canonical = mango_css::values::color::canonical_specified_color(&specified)?;
        return Some(vec![(p, canonical)]);
    }

    // `opacity` serializes percentages as numbers.
    if p == "opacity" {
        if let Some(n) = parse_alpha_number(&specified) {
            return Some(vec![(p, format_css_number(n))]);
        }
        let lower = specified.to_ascii_lowercase();
        if lower.starts_with("calc(")
            || lower.starts_with("min(")
            || lower.starts_with("max(")
            || lower.starts_with("clamp(")
        {
            return Some(vec![(p, specified)]);
        }
        return None;
    }

    let decls = mango_css::parse_declaration_list(&format!("{p}: {v}"));
    if decls.is_empty() {
        return None;
    }

    // CSSOM § 6.7.2 ("serialize a CSS value") requires the *specified* value to
    // round-trip through `setProperty()` / `getPropertyValue()`. Recomputing the
    // value from the parsed AST would rewrite `color: red` into
    // `rgb(255, 0, 0)`, so for a non-shorthand property we echo the value text
    // back. Shorthands are still expanded into their longhands.
    if decls.len() == 1 && decls[0].name == p {
        if p == "text-decoration-line"
            || p == "align-self"
            || p == "justify-self"
            || matches!(decls[0].value, mango_css::Value::Number(_))
            || matches!(decls[0].value, mango_css::Value::TimingFunction(_))
            || matches!(
                decls[0].value,
                mango_css::Value::Length(mango_css::Length::Calc(_) | mango_css::Length::Math(_))
            )
        {
            return Some(vec![(p.clone(), decls[0].value.to_css_string())]);
        }
        if v.trim() == "0" && matches!(decls[0].value, mango_css::Value::Length(_)) {
            return Some(vec![(p.clone(), "0px".to_string())]);
        }
        let specified = strip_important(v);
        return Some(vec![(p.clone(), specified)]);
    }

    let mut result = Vec::with_capacity(decls.len());
    for d in decls {
        result.push((d.name.to_string(), d.value.to_css_string()));
    }
    Some(result)
}

/// Parses an `<alpha-value>` number or percentage.
fn parse_alpha_number(value: &str) -> Option<f32> {
    let t = value.trim();
    if let Some(pct) = t.strip_suffix('%') {
        return pct.trim().parse::<f32>().ok().map(|n| n / 100.0);
    }
    t.parse::<f32>().ok()
}

/// Formats a number the way CSSOM does (no exponent, no trailing zeros).
fn format_css_number(n: f32) -> String {
    if n == 0.0 {
        return "0".to_string();
    }
    let rounded = (n * 10000.0).round() / 10000.0;
    if (rounded - rounded.round()).abs() < 1e-6 {
        format!("{:.0}", rounded.round())
    } else {
        let mut s = format!("{rounded}");
        while s.contains('.') && s.ends_with('0') {
            s.pop();
        }
        s
    }
}

/// Removes a trailing `!important` annotation from a declaration value.
fn strip_important(value: &str) -> String {
    let lower = value.to_ascii_lowercase();
    match lower.rfind("!important") {
        Some(idx) if idx + "!important".len() >= lower.len() => {
            let trimmed = value[..idx].trim_end();
            trimmed.to_string()
        }
        _ => value.to_string(),
    }
}

/// Evaluates `CSS.supports(property, value)` or `CSS.supports(condition)`.
pub fn op_mango_css_supports(
    prop_or_condition: String,
    value: Option<String>,
) -> bool {
    mango_css::supports(&prop_or_condition, value.as_deref())
}

/// Returns JSON description of synced CSS `@keyframes` animations for `node_id`.
pub fn op_mango_get_css_animations(state: &mut OpState, node_id: u32) -> String {
    let Some(css_anims) = state.try_borrow::<crate::dom_bindings::CssAnimationsState>() else {
        return "{\"synced\":false,\"items\":[],\"keyframes\":[]}".to_string();
    };
    let mut guard = css_anims.0.borrow_mut();
    guard.has_js_observers = true;
    let keyframes: Vec<&String> = guard.keyframe_names.iter().collect();
    let kf_json = serde_json::to_string(&keyframes).unwrap_or_else(|_| "[]".to_string());
    if let Some(items) = guard.snapshots.get(&node_id) {
        let mut parts = Vec::with_capacity(items.len());
        for a in items {
            let ps = if a.finished { "finished" } else { "running" };
            let name_json = serde_json::to_string(&a.name).unwrap_or_else(|_| "\"\"".to_string());
            parts.push(format!(
                "{{\"name\":{name_json},\"duration\":{},\"delay\":{},\"currentTime\":{},\"playState\":\"{ps}\"}}",
                a.duration_ms, a.delay_ms, a.elapsed_ms
            ));
        }
        format!(
            "{{\"synced\":true,\"items\":[{}],\"keyframes\":{kf_json}}}",
            parts.join(",")
        )
    } else {
        format!("{{\"synced\":false,\"items\":[],\"keyframes\":{kf_json}}}")
    }
}
