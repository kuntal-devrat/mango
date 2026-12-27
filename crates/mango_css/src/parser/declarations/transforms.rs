use crate::parser::declarations::gradient::token_to_string;
use crate::tokenizer::Token;
use crate::values::{Length, Transform, TransformFunction, Value};
use lightningcss::properties::transform::{Transform as LcTransform, TransformList};
use lightningcss::traits::Parse;
use lightningcss::values::length::{LengthPercentage, LengthValue};
use lightningcss::values::percentage::{DimensionPercentage, NumberOrPercentage};

fn length_val_to_mango(lv: &LengthValue) -> Length {
    let (val, unit) = lv.to_unit_value();
    match unit {
        "px" => Length::Px(val),
        "em" => Length::Em(val),
        "rem" => Length::Rem(val),
        "ex" => Length::Ex(val),
        "vw" => Length::Vw(val),
        "vh" => Length::Vh(val),
        "vmin" => Length::Vmin(val),
        "vmax" => Length::Vmax(val),
        "cqw" => Length::Cqw(val),
        "cqh" => Length::Cqh(val),
        "cqi" => Length::Cqi(val),
        "cqb" => Length::Cqb(val),
        "cqmin" => Length::Cqmin(val),
        "cqmax" => Length::Cqmax(val),
        _ => {
            if let Some(px) = lv.to_px() {
                Length::Px(px)
            } else {
                Length::Px(val)
            }
        }
    }
}

fn length_percentage_to_mango(lp: &LengthPercentage) -> Length {
    match lp {
        DimensionPercentage::Dimension(d) => length_val_to_mango(d),
        DimensionPercentage::Percentage(p) => Length::Percent(p.0 * 100.0),
        DimensionPercentage::Calc(_) => Length::Px(0.0),
    }
}

fn length_percentage_to_px(lp: &LengthPercentage) -> f32 {
    match lp {
        DimensionPercentage::Dimension(d) => d.to_px().unwrap_or(0.0),
        DimensionPercentage::Percentage(_) => 0.0,
        DimensionPercentage::Calc(_) => 0.0,
    }
}

fn is_pure_px(lp: &LengthPercentage) -> Option<f32> {
    match lp {
        DimensionPercentage::Dimension(LengthValue::Px(px)) => Some(*px),
        _ => None,
    }
}

fn num_or_pct_to_f32(np: &NumberOrPercentage) -> f32 {
    match np {
        NumberOrPercentage::Number(n) => *n,
        NumberOrPercentage::Percentage(p) => p.0,
    }
}

/// Tries to parse `transform: func(...) func(...) ...` from the token slice.
pub fn try_parse_transform_list(tokens: &[Token]) -> Option<Value> {
    let text: String = tokens.iter().map(token_to_string).collect();
    let text_lower = text.trim().to_ascii_lowercase();
    if text_lower == "none" {
        return Some(Value::Transform(Transform::default()));
    }
    let has_transform = [
        "translate(",
        "translatex(",
        "translatey(",
        "translatez(",
        "translate3d(",
        "rotate(",
        "rotatex(",
        "rotatey(",
        "rotatez(",
        "rotate3d(",
        "scale(",
        "scalex(",
        "scaley(",
        "scalez(",
        "scale3d(",
        "skew(",
        "skewx(",
        "skewy(",
        "matrix(",
        "matrix3d(",
        "perspective(",
    ]
    .iter()
    .any(|f| text_lower.contains(f));
    if !has_transform {
        return None;
    }

    let raw = text.trim();

    // Fast and standard-compliant path using lightningcss
    if let Ok(list) = TransformList::parse_string(raw) {
        if !list.0.is_empty() {
            let mut funcs = Vec::with_capacity(list.0.len());
            for t in list.0 {
                let f = match t {
                    LcTransform::Translate(x, y) => {
                        if let (Some(px_x), Some(px_y)) = (is_pure_px(&x), is_pure_px(&y)) {
                            TransformFunction::Translate(px_x, px_y)
                        } else {
                            TransformFunction::TranslateLen(
                                length_percentage_to_mango(&x),
                                length_percentage_to_mango(&y),
                            )
                        }
                    }
                    LcTransform::TranslateX(x) => {
                        if let Some(px) = is_pure_px(&x) {
                            TransformFunction::TranslateX(px)
                        } else {
                            TransformFunction::TranslateXLen(length_percentage_to_mango(&x))
                        }
                    }
                    LcTransform::TranslateY(y) => {
                        if let Some(px) = is_pure_px(&y) {
                            TransformFunction::TranslateY(px)
                        } else {
                            TransformFunction::TranslateYLen(length_percentage_to_mango(&y))
                        }
                    }
                    LcTransform::TranslateZ(z) => {
                        TransformFunction::TranslateZ(z.to_px().unwrap_or(0.0))
                    }
                    LcTransform::Translate3d(x, y, z) => TransformFunction::Translate3d(
                        length_percentage_to_px(&x),
                        length_percentage_to_px(&y),
                        z.to_px().unwrap_or(0.0),
                    ),
                    LcTransform::Rotate(a) => TransformFunction::Rotate(a.to_degrees()),
                    LcTransform::RotateX(a) => TransformFunction::RotateX(a.to_degrees()),
                    LcTransform::RotateY(a) => TransformFunction::RotateY(a.to_degrees()),
                    LcTransform::RotateZ(a) => TransformFunction::RotateZ(a.to_degrees()),
                    LcTransform::Rotate3d(x, y, z, a) => {
                        TransformFunction::Rotate3d(x, y, z, a.to_degrees())
                    }
                    LcTransform::Scale(x, y) => {
                        TransformFunction::Scale(num_or_pct_to_f32(&x), num_or_pct_to_f32(&y))
                    }
                    LcTransform::ScaleX(x) => TransformFunction::ScaleX(num_or_pct_to_f32(&x)),
                    LcTransform::ScaleY(y) => TransformFunction::ScaleY(num_or_pct_to_f32(&y)),
                    LcTransform::ScaleZ(z) => TransformFunction::ScaleZ(num_or_pct_to_f32(&z)),
                    LcTransform::Scale3d(x, y, z) => TransformFunction::Scale3d(
                        num_or_pct_to_f32(&x),
                        num_or_pct_to_f32(&y),
                        num_or_pct_to_f32(&z),
                    ),
                    LcTransform::Skew(ax, ay) => {
                        TransformFunction::Skew(ax.to_degrees(), ay.to_degrees())
                    }
                    LcTransform::SkewX(ax) => TransformFunction::Skew(ax.to_degrees(), 0.0),
                    LcTransform::SkewY(ay) => TransformFunction::Skew(0.0, ay.to_degrees()),
                    LcTransform::Perspective(p) => {
                        TransformFunction::Perspective(p.to_px().unwrap_or(0.0))
                    }
                    LcTransform::Matrix(m) => {
                        TransformFunction::Matrix(m.a, m.b, m.c, m.d, m.e, m.f)
                    }
                    LcTransform::Matrix3d(m) => TransformFunction::Matrix3d([
                        m.m11, m.m12, m.m13, m.m14, m.m21, m.m22, m.m23, m.m24, m.m31, m.m32,
                        m.m33, m.m34, m.m41, m.m42, m.m43, m.m44,
                    ]),
                };
                funcs.push(f);
            }
            return Some(Value::Transform(Transform(funcs)));
        }
    }

    let mut funcs: Vec<TransformFunction> = Vec::new();
    let raw = text.trim();
    let mut remaining = raw;
    loop {
        remaining = remaining.trim_start();
        if remaining.is_empty() {
            break;
        }
        let Some(paren_pos) = remaining.find('(') else {
            break;
        };
        let fn_name = remaining[..paren_pos].trim().to_ascii_lowercase();
        let args_start = paren_pos + 1;
        let mut depth = 1;
        let mut end = None;
        for (i, ch) in remaining[args_start..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(args_start + i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let (args_str, rest) = match end {
            Some(close_pos) => (
                remaining[args_start..close_pos].trim(),
                &remaining[close_pos + 1..],
            ),
            None => (remaining[args_start..].trim(), ""),
        };
        remaining = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());

        let parse_num = |s: &str| -> f32 {
            let trimmed = s.trim();
            let clean = trimmed.trim_end_matches("px").trim_end_matches('%');
            clean.parse::<f32>().unwrap_or(0.0)
        };

        let parse_len = |s: &str| -> Length {
            let trimmed = s.trim();
            if let Some(p) = trimmed.strip_suffix('%') {
                Length::Percent(p.trim().parse::<f32>().unwrap_or(0.0))
            } else if let Some(px) = trimmed.strip_suffix("px") {
                Length::Px(px.trim().parse::<f32>().unwrap_or(0.0))
            } else if let Some(em) = trimmed.strip_suffix("em") {
                Length::Em(em.trim().parse::<f32>().unwrap_or(0.0))
            } else if let Some(rem) = trimmed.strip_suffix("rem") {
                Length::Rem(rem.trim().parse::<f32>().unwrap_or(0.0))
            } else {
                Length::Px(trimmed.parse::<f32>().unwrap_or(0.0))
            }
        };
        let is_len = |s: &str| -> bool {
            let trimmed = s.trim();
            trimmed.ends_with('%') || trimmed.ends_with("em") || trimmed.ends_with("rem")
        };

        let parse_angle = |s: &str| -> f32 {
            let trimmed = s.trim().to_ascii_lowercase();
            if let Some(deg_str) = trimmed.strip_suffix("deg") {
                deg_str.trim().parse::<f32>().unwrap_or(0.0)
            } else if let Some(rad_str) = trimmed.strip_suffix("rad") {
                rad_str.trim().parse::<f32>().unwrap_or(0.0) * (180.0 / std::f32::consts::PI)
            } else if let Some(grad_str) = trimmed.strip_suffix("grad") {
                grad_str.trim().parse::<f32>().unwrap_or(0.0) * 0.9
            } else if let Some(turn_str) = trimmed.strip_suffix("turn") {
                turn_str.trim().parse::<f32>().unwrap_or(0.0) * 360.0
            } else {
                trimmed.parse::<f32>().unwrap_or(0.0)
            }
        };

        let parts: Vec<&str> = if args_str.contains(',') {
            args_str.split(',').collect()
        } else {
            args_str.split_whitespace().collect()
        };
        let get_num = |idx: usize| -> f32 { parts.get(idx).map(|s| parse_num(s)).unwrap_or(0.0) };
        let get_ang = |idx: usize| -> f32 { parts.get(idx).map(|s| parse_angle(s)).unwrap_or(0.0) };

        let f = match fn_name.as_str() {
            "translate" => {
                let s0 = parts.first().copied().unwrap_or("");
                let s1 = parts.get(1).copied().unwrap_or("");
                if is_len(s0) || is_len(s1) {
                    TransformFunction::TranslateLen(parse_len(s0), parse_len(s1))
                } else {
                    let tx = get_num(0);
                    let ty = if parts.len() > 1 { get_num(1) } else { 0.0 };
                    TransformFunction::Translate(tx, ty)
                }
            }
            "translatex" => {
                let s0 = parts.first().copied().unwrap_or("");
                if is_len(s0) {
                    TransformFunction::TranslateXLen(parse_len(s0))
                } else {
                    TransformFunction::TranslateX(get_num(0))
                }
            }
            "translatey" => {
                let s0 = parts.first().copied().unwrap_or("");
                if is_len(s0) {
                    TransformFunction::TranslateYLen(parse_len(s0))
                } else {
                    TransformFunction::TranslateY(get_num(0))
                }
            }
            "translatez" => TransformFunction::TranslateZ(get_num(0)),
            "translate3d" => TransformFunction::Translate3d(get_num(0), get_num(1), get_num(2)),
            "rotate" => TransformFunction::Rotate(get_ang(0)),
            "rotatex" => TransformFunction::RotateX(get_ang(0)),
            "rotatey" => TransformFunction::RotateY(get_ang(0)),
            "rotatez" => TransformFunction::RotateZ(get_ang(0)),
            "rotate3d" => {
                TransformFunction::Rotate3d(get_num(0), get_num(1), get_num(2), get_ang(3))
            }
            "scale" => {
                let sx = get_num(0);
                let sy = if parts.len() > 1 { get_num(1) } else { sx };
                TransformFunction::Scale(sx, sy)
            }
            "scalex" => TransformFunction::ScaleX(get_num(0)),
            "scaley" => TransformFunction::ScaleY(get_num(0)),
            "scalez" => TransformFunction::ScaleZ(get_num(0)),
            "scale3d" => TransformFunction::Scale3d(get_num(0), get_num(1), get_num(2)),
            "skew" => {
                let ax = get_ang(0);
                let ay = if parts.len() > 1 { get_ang(1) } else { 0.0 };
                TransformFunction::Skew(ax, ay)
            }
            "skewx" => TransformFunction::Skew(get_ang(0), 0.0),
            "skewy" => TransformFunction::Skew(0.0, get_ang(0)),
            "matrix" => TransformFunction::Matrix(
                get_num(0),
                get_num(1),
                get_num(2),
                get_num(3),
                get_num(4),
                get_num(5),
            ),
            "matrix3d" => {
                let mut m = [0.0f32; 16];
                for (i, p) in parts.iter().enumerate().take(16) {
                    m[i] = parse_num(p);
                }
                TransformFunction::Matrix3d(m)
            }
            "perspective" => TransformFunction::Perspective(get_num(0)),
            _ => break,
        };
        funcs.push(f);
    }
    if funcs.is_empty() {
        return None;
    }
    Some(Value::Transform(Transform(funcs)))
}

/// Splits a token slice on top-level commas into sub-slices without dropping whitespace.
pub(crate) fn split_tokens_by_top_level_comma(tokens: &[Token]) -> Vec<&[Token]> {
    let mut chunks = Vec::new();
    let mut start = 0;
    let mut depth = 0i32;
    for (i, tok) in tokens.iter().enumerate() {
        match tok {
            Token::OpenParen | Token::OpenBracket | Token::OpenCurly => depth += 1,
            Token::CloseParen | Token::CloseBracket | Token::CloseCurly => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            Token::Comma if depth == 0 => {
                chunks.push(&tokens[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start <= tokens.len() {
        chunks.push(&tokens[start..]);
    }
    chunks
}
