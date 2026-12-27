use lightningcss::traits::Parse;

use crate::parser::declarations::gradient::token_to_string;
use crate::parser::declarations::value::parse_value_from_tokens;
use crate::tokenizer::Token;
use crate::values::Value;

pub fn parse_var_call(tokens: &[Token]) -> Option<(Value, usize)> {
    if tokens.is_empty() {
        return None;
    }
    let mut idx = 0;
    while idx < tokens.len() && matches!(tokens[idx], Token::Whitespace | Token::Comment(_)) {
        idx += 1;
    }
    if idx >= tokens.len() {
        return None;
    }
    match &tokens[idx] {
        Token::Ident(name) if name.eq_ignore_ascii_case("var") => {}
        _ => return None,
    }
    idx += 1;
    while idx < tokens.len() && matches!(tokens[idx], Token::Whitespace | Token::Comment(_)) {
        idx += 1;
    }
    if idx >= tokens.len() || tokens[idx] != Token::OpenParen {
        return None;
    }
    idx += 1; // consume OpenParen

    // Find matching CloseParen, handling nested parens
    let mut depth = 1;
    let mut close_idx = None;
    for (j, tok) in tokens.iter().enumerate().skip(idx) {
        match tok {
            Token::OpenParen => depth += 1,
            Token::CloseParen => {
                depth -= 1;
                if depth == 0 {
                    close_idx = Some(j);
                    break;
                }
            }
            _ => {}
        }
    }
    let close_idx = close_idx?;
    let inner_tokens = &tokens[idx..close_idx];
    let total_consumed = close_idx + 1;

    // Find first comma at depth 0
    let mut inner_depth = 0;
    let mut comma_idx = None;
    for (k, tok) in inner_tokens.iter().enumerate() {
        match tok {
            Token::OpenParen => inner_depth += 1,
            Token::CloseParen => {
                if inner_depth > 0 {
                    inner_depth -= 1;
                }
            }
            Token::Comma if inner_depth == 0 => {
                comma_idx = Some(k);
                break;
            }
            _ => {}
        }
    }

    let (var_name_tokens, fallback_tokens) = match comma_idx {
        Some(k) => (&inner_tokens[..k], Some(&inner_tokens[k + 1..])),
        None => (inner_tokens, None),
    };

    let mut var_name = String::new();
    for tok in var_name_tokens {
        match tok {
            Token::Whitespace | Token::Comment(_) => {}
            Token::Ident(name) => {
                var_name = name.clone();
                break;
            }
            _ => {}
        }
    }

    if var_name.is_empty() {
        return None;
    }

    let fallback = if let Some(fb_tokens) = fallback_tokens {
        parse_value_from_tokens(fb_tokens)
            .or_else(|| {
                let mut raw = String::new();
                for tok in fb_tokens {
                    raw.push_str(&token_to_string(tok));
                }
                let trimmed = raw.trim().to_string();
                if !trimmed.is_empty() {
                    Some(Value::String(trimmed))
                } else {
                    None
                }
            })
            .map(Box::new)
    } else {
        None
    };

    Some((
        Value::Var {
            name: var_name,
            fallback,
        },
        total_consumed,
    ))
}

pub fn parse_color_fn(tokens: &[Token]) -> Option<(Value, usize)> {
    if tokens.is_empty() {
        return None;
    }
    let mut idx = 0;
    while idx < tokens.len() && matches!(tokens[idx], Token::Whitespace | Token::Comment(_)) {
        idx += 1;
    }
    if idx >= tokens.len() {
        return None;
    }
    let fn_name = match &tokens[idx] {
        Token::Ident(name)
            if name.eq_ignore_ascii_case("rgb")
                || name.eq_ignore_ascii_case("rgba")
                || name.eq_ignore_ascii_case("hsl")
                || name.eq_ignore_ascii_case("hsla")
                || name.eq_ignore_ascii_case("hwb")
                || name.eq_ignore_ascii_case("lab")
                || name.eq_ignore_ascii_case("lch")
                || name.eq_ignore_ascii_case("oklab")
                || name.eq_ignore_ascii_case("oklch")
                || name.eq_ignore_ascii_case("color")
                || name.eq_ignore_ascii_case("color-mix")
                || name.eq_ignore_ascii_case("color-layers")
                || name.eq_ignore_ascii_case("contrast-color")
                || name.eq_ignore_ascii_case("alpha")
                || name.eq_ignore_ascii_case("light-dark") =>
        {
            name.clone()
        }
        _ => return None,
    };
    idx += 1;
    while idx < tokens.len() && matches!(tokens[idx], Token::Whitespace | Token::Comment(_)) {
        idx += 1;
    }
    if idx >= tokens.len() || tokens[idx] != Token::OpenParen {
        return None;
    }
    idx += 1; // consume OpenParen

    let mut depth = 1;
    let mut close_idx = None;
    for (j, tok) in tokens.iter().enumerate().skip(idx) {
        match tok {
            Token::OpenParen => depth += 1,
            Token::CloseParen => {
                depth -= 1;
                if depth == 0 {
                    close_idx = Some(j);
                    break;
                }
            }
            _ => {}
        }
    }
    let close_idx = close_idx?;
    let mut call_str = fn_name;
    for t in &tokens[idx - 1..=close_idx] {
        call_str.push_str(&token_to_string(t));
    }
    if let Some(col) = Value::parse_color(&call_str) {
        return Some((Value::Color(col), close_idx + 1));
    }
    let lower = call_str.to_ascii_lowercase();
    if lower.contains("var(")
        || lower.contains("currentcolor")
        || lower.contains("from ")
        || lower.contains("calc(")
        || lower.contains("sibling-index")
        || lower.contains("color-mix(")
        || lower.contains("color-layers(")
        || lower.contains("contrast-color(")
        || lower.contains("em")
        || lower.contains("sign(")
    {
        return Some((Value::String(call_str), close_idx + 1));
    }
    None
}

pub fn parse_url_fn(tokens: &[Token]) -> Option<(Value, usize)> {
    let mut idx = 0;
    while idx < tokens.len() && matches!(tokens[idx], Token::Whitespace | Token::Comment(_)) {
        idx += 1;
    }
    if idx >= tokens.len() {
        return None;
    }
    match &tokens[idx] {
        Token::Ident(name) if name.eq_ignore_ascii_case("url") => {}
        _ => return None,
    }
    idx += 1;
    while idx < tokens.len() && matches!(tokens[idx], Token::Whitespace | Token::Comment(_)) {
        idx += 1;
    }
    if idx >= tokens.len() || tokens[idx] != Token::OpenParen {
        return None;
    }
    idx += 1; // consume OpenParen

    let mut depth = 1;
    let mut close_idx = None;
    for (j, tok) in tokens.iter().enumerate().skip(idx) {
        match tok {
            Token::OpenParen => depth += 1,
            Token::CloseParen => {
                depth -= 1;
                if depth == 0 {
                    close_idx = Some(j);
                    break;
                }
            }
            _ => {}
        }
    }
    let close_idx = close_idx?;
    let inner_tokens = &tokens[idx..close_idx];
    let mut url_str = String::new();
    for t in inner_tokens {
        match t {
            Token::Whitespace | Token::Comment(_) => {}
            Token::String(s) => url_str.push_str(s),
            _ => url_str.push_str(&token_to_string(t)),
        }
    }
    let url_str = url_str
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_string();
    Some((Value::Url(url_str), close_idx + 1))
}

/// Parses CSS Images Level 4 `image(<color>)` into a solid linear gradient swatch.
pub fn parse_image_fn(tokens: &[Token]) -> Option<(Value, usize)> {
    let mut idx = 0;
    while idx < tokens.len() && matches!(tokens[idx], Token::Whitespace | Token::Comment(_)) {
        idx += 1;
    }
    match tokens.get(idx)? {
        Token::Ident(name) if name.eq_ignore_ascii_case("image") => {}
        _ => return None,
    }
    idx += 1;
    while idx < tokens.len() && matches!(tokens[idx], Token::Whitespace | Token::Comment(_)) {
        idx += 1;
    }
    if tokens.get(idx) != Some(&Token::OpenParen) {
        return None;
    }
    idx += 1;

    let mut depth = 1usize;
    let mut close_idx = None;
    for (j, tok) in tokens.iter().enumerate().skip(idx) {
        match tok {
            Token::OpenParen => depth += 1,
            Token::CloseParen => {
                depth -= 1;
                if depth == 0 {
                    close_idx = Some(j);
                    break;
                }
            }
            _ => {}
        }
    }
    let close_idx = close_idx?;
    let inner = &tokens[idx..close_idx];
    let color_str: String = inner
        .iter()
        .filter(|t| !matches!(t, Token::Comment(_)))
        .map(token_to_string)
        .collect();
    let trimmed = color_str.trim();
    let stop = if trimmed.eq_ignore_ascii_case("currentcolor") {
        let mut s = crate::values::ColorStop::new(mango_core::Color::BLACK, Some(0.0), None);
        s.is_current_color = true;
        s
    } else {
        let c = Value::parse_color(trimmed)?;
        crate::values::ColorStop::new(c, Some(0.0), None)
    };
    let end_stop = stop.clone();
    let grad = crate::values::Gradient::Linear {
        angle_deg: 180.0,
        stops: vec![stop, end_stop],
        repeating: false,
    };
    Some((Value::Gradient(Box::new(grad)), close_idx + 1))
}

/// Parses CSS `aspect-ratio: auto || <ratio>` using `lightningcss::values::ratio::Ratio`.
pub fn try_parse_aspect_ratio(tokens: &[Token]) -> Option<Value> {
    if tokens.is_empty() {
        return None;
    }
    if let Some((var_val, consumed)) = parse_var_call(tokens) {
        let remaining = &tokens[consumed..];
        if remaining
            .iter()
            .all(|t| matches!(t, Token::Whitespace | Token::Comment(_)))
        {
            return Some(var_val);
        }
    }

    let filtered: Vec<&Token> = tokens
        .iter()
        .filter(|t| !matches!(t, Token::Whitespace | Token::Comment(_)))
        .collect();
    if filtered.is_empty() {
        return None;
    }

    let mut ratio_tokens = Vec::new();
    let mut has_auto = false;

    for tok in &filtered {
        if let Token::Ident(s) = tok
            && s.eq_ignore_ascii_case("auto")
        {
            has_auto = true;
        } else {
            ratio_tokens.push(token_to_string(tok));
        }
    }

    if ratio_tokens.is_empty() {
        if has_auto {
            return Some(Value::Keyword("auto".to_string()));
        }
        return None;
    }

    let ratio_str = ratio_tokens.join("");
    if let Ok(ratio) = lightningcss::values::ratio::Ratio::parse_string(&ratio_str) {
        if ratio.0 > 0.0 && ratio.1 > 0.0 {
            return Some(Value::Number(ratio.0 / ratio.1));
        }
    }

    None
}
