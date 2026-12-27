use std::sync::Arc;

use mango_css::computed::ComputedStyle;

use super::atom::{InlineAtom, InlineAtomKind};
use super::metrics::measure_text_width_with_style_and_spacing;
use super::shaping::{
    is_cjk_char, is_cjk_closing_punct, is_cjk_opening_punct, is_combining_mark, style_font_metrics,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_text_atoms(
    raw_text: &str,
    style: &Arc<ComputedStyle>,
    out: &mut Vec<InlineAtom>,
    container_width: f32,
    current_link_smol: &Option<smol_str::SmolStr>,
    current_frame_smol: &Option<smol_str::SmolStr>,
    next_owner_id: Option<mango_html::dom::NodeId>,
) {
    let font_size = style.font_size;
    let m = style_font_metrics(style);
    let weight = m.weight;
    let family = m.family;
    let line_height = m.line_height;

    // Most page text uses `text-transform: none`. Keep that path borrowed;
    // allocating a String per DOM text node adds up on large documents.
    let transformed_text = match style.text_transform {
        mango_css::values::TextTransform::None => std::borrow::Cow::Borrowed(raw_text),
        _ => std::borrow::Cow::Owned(style.text_transform.apply(raw_text)),
    };
    let transformed_text = if style.hyphens() == mango_css::values::Hyphens::None
        && !transformed_text.is_ascii()
        && transformed_text.contains('\u{00AD}')
    {
        std::borrow::Cow::Owned(transformed_text.replace('\u{00AD}', ""))
    } else {
        transformed_text
    };
    let shaped_text = if !transformed_text.is_ascii()
        && transformed_text
            .chars()
            .any(crate::shaping::is_complex_char)
    {
        std::borrow::Cow::Owned(crate::shaping::shape_complex_script(&transformed_text))
    } else {
        transformed_text
    };
    let text = shaped_text.as_ref();
    let ws = style.white_space;
    let preserve_spaces = matches!(
        ws,
        mango_css::values::WhiteSpace::Pre
            | mango_css::values::WhiteSpace::PreWrap
            | mango_css::values::WhiteSpace::BreakSpaces
    );
    let preserve_newlines = matches!(
        ws,
        mango_css::values::WhiteSpace::Pre
            | mango_css::values::WhiteSpace::PreWrap
            | mango_css::values::WhiteSpace::PreLine
            | mango_css::values::WhiteSpace::BreakSpaces
    );
    let letter_spacing_px = style
        .letter_spacing()
        .to_px(font_size, 16.0, container_width);
    let word_spacing_px = style.word_spacing().to_px(font_size, 16.0, container_width);
    let word_break = style.word_break();

    let push_word = |word: &str, out: &mut Vec<InlineAtom>| {
        if word.is_empty() {
            return;
        }
        if word_break == mango_css::values::WordBreak::BreakAll {
            for g in unicode_segmentation::UnicodeSegmentation::graphemes(word, true) {
                let w = measure_text_width_with_style_and_spacing(
                    g,
                    font_size,
                    weight,
                    family,
                    letter_spacing_px,
                );
                out.push(InlineAtom {
                    kind: InlineAtomKind::Text {
                        text: g.into(),
                        is_space: false,
                    },
                    style: style.clone(),
                    width: w,
                    height: line_height,
                    link_target: current_link_smol.clone(),
                    link_frame: current_frame_smol.clone(),
                    owner_inline_id: next_owner_id,
                });
            }
        } else {
            let w = measure_text_width_with_style_and_spacing(
                word,
                font_size,
                weight,
                family,
                letter_spacing_px,
            );
            out.push(InlineAtom {
                kind: InlineAtomKind::Text {
                    text: word.into(),
                    is_space: false,
                },
                style: style.clone(),
                width: w,
                height: line_height,
                link_target: current_link_smol.clone(),
                link_frame: current_frame_smol.clone(),
                owner_inline_id: next_owner_id,
            });
        }
    };

    let mut cached_space_w: Option<f32> = None;
    let mut single_space_width = || -> f32 {
        *cached_space_w.get_or_insert_with(|| {
            (measure_text_width_with_style_and_spacing(
                " ",
                font_size,
                weight,
                family,
                letter_spacing_px,
            ) + word_spacing_px)
                .max(0.0)
        })
    };

    let mut push_space = |is_tab: bool, out: &mut Vec<InlineAtom>| {
        let (space_char, space_w) = if is_tab {
            (
                "    ",
                (measure_text_width_with_style_and_spacing(
                    "    ",
                    font_size,
                    weight,
                    family,
                    letter_spacing_px,
                ) + word_spacing_px)
                    .max(0.0),
            )
        } else {
            (" ", single_space_width())
        };
        out.push(InlineAtom {
            kind: InlineAtomKind::Text {
                text: space_char.into(),
                is_space: true,
            },
            style: style.clone(),
            width: space_w,
            height: line_height,
            link_target: current_link_smol.clone(),
            link_frame: current_frame_smol.clone(),
            owner_inline_id: next_owner_id,
        });
    };

    let mut word_start: Option<usize> = None;
    let not_break_all = word_break != mango_css::values::WordBreak::BreakAll;

    if text.is_ascii() {
        let bytes = text.as_bytes();
        for (idx, &b) in bytes.iter().enumerate() {
            if b == b'\n' {
                if let Some(ws_idx) = word_start.take() {
                    push_word(&text[ws_idx..idx], out);
                }
                if preserve_newlines {
                    out.push(InlineAtom {
                        kind: InlineAtomKind::LineBreak { is_br: false },
                        style: style.clone(),
                        width: 0.0,
                        height: line_height,
                        link_target: current_link_smol.clone(),
                        link_frame: current_frame_smol.clone(),
                        owner_inline_id: next_owner_id,
                    });
                } else if prev_non_oof_is_not_space(out, true) {
                    push_space(false, out);
                }
            } else if b.is_ascii_whitespace() {
                if let Some(ws_idx) = word_start.take() {
                    push_word(&text[ws_idx..idx], out);
                }
                if ws == mango_css::values::WhiteSpace::BreakSpaces
                    || preserve_spaces
                    || prev_non_oof_is_word(out)
                {
                    push_space(b == b'\t', out);
                }
            } else if not_break_all
                && matches!(
                    b,
                    b')' | b']' | b'}' | b'>' | b'!' | b'?' | b',' | b'.' | b':' | b';'
                )
            {
                if let Some(ws_idx) = word_start.take() {
                    push_word(&text[ws_idx..=idx], out);
                } else if !try_attach_char_to_last_atom(
                    out,
                    b as char,
                    font_size,
                    weight,
                    family,
                    letter_spacing_px,
                ) {
                    word_start = Some(idx);
                }
            } else if not_break_all && matches!(b, b'(' | b'[' | b'{' | b'<') {
                if let Some(ws_idx) = word_start
                    && !bytes[ws_idx..idx]
                        .iter()
                        .all(|&pb| matches!(pb, b'(' | b'[' | b'{' | b'<'))
                {
                    push_word(&text[ws_idx..idx], out);
                    word_start = Some(idx);
                } else if word_start.is_none() {
                    word_start = Some(idx);
                }
            } else if word_start.is_none() {
                word_start = Some(idx);
            }
        }
    } else {
        // Stream UAX #14 soft-break opportunities for non-ASCII text without heap allocation.
        let mut uax14_iter = (not_break_all && word_break != mango_css::values::WordBreak::KeepAll)
            .then(|| {
                unicode_linebreak::linebreaks(text).filter_map(|(pos, opp)| {
                    (opp == unicode_linebreak::BreakOpportunity::Allowed
                        && pos > 0
                        && pos < text.len())
                        .then_some(pos)
                })
            });
        let mut next_break = uax14_iter.as_mut().and_then(|it| it.next());

        for (idx, ch) in text.char_indices() {
            while let Some(bpos) = next_break
                && bpos < idx
            {
                next_break = uax14_iter.as_mut().and_then(|it| it.next());
            }
            if next_break == Some(idx)
                && !ch.is_ascii_whitespace()
                && !is_cjk_closing_punct(ch)
                && !is_combining_mark(ch)
                && let Some(ws_idx) = word_start.take()
            {
                push_word(&text[ws_idx..idx], out);
                out.push(InlineAtom {
                    kind: InlineAtomKind::WordBreakOpportunity,
                    style: style.clone(),
                    width: 0.0,
                    height: 0.0,
                    link_target: current_link_smol.clone(),
                    link_frame: current_frame_smol.clone(),
                    owner_inline_id: next_owner_id,
                });
                next_break = uax14_iter.as_mut().and_then(|it| it.next());
            }
            if ch == '\u{00AD}' {
                if style.hyphens() != mango_css::values::Hyphens::None {
                    if let Some(ws_idx) = word_start.take() {
                        push_word(&text[ws_idx..idx], out);
                    }
                    out.push(InlineAtom {
                        kind: InlineAtomKind::SoftHyphen,
                        style: style.clone(),
                        width: 0.0,
                        height: 0.0,
                        link_target: current_link_smol.clone(),
                        link_frame: current_frame_smol.clone(),
                        owner_inline_id: next_owner_id,
                    });
                }
            } else if ch == '\u{200B}' {
                if let Some(ws_idx) = word_start.take() {
                    push_word(&text[ws_idx..idx], out);
                }
                out.push(InlineAtom {
                    kind: InlineAtomKind::WordBreakOpportunity,
                    style: style.clone(),
                    width: 0.0,
                    height: 0.0,
                    link_target: current_link_smol.clone(),
                    link_frame: current_frame_smol.clone(),
                    owner_inline_id: next_owner_id,
                });
            } else if ch == '\n' {
                if let Some(ws_idx) = word_start.take() {
                    push_word(&text[ws_idx..idx], out);
                }
                if preserve_newlines {
                    out.push(InlineAtom {
                        kind: InlineAtomKind::LineBreak { is_br: false },
                        style: style.clone(),
                        width: 0.0,
                        height: line_height,
                        link_target: current_link_smol.clone(),
                        link_frame: current_frame_smol.clone(),
                        owner_inline_id: next_owner_id,
                    });
                } else if prev_non_oof_is_not_space(out, true) {
                    push_space(false, out);
                }
            } else if ch.is_ascii_whitespace() {
                if let Some(ws_idx) = word_start.take() {
                    push_word(&text[ws_idx..idx], out);
                }
                if ws == mango_css::values::WhiteSpace::BreakSpaces
                    || preserve_spaces
                    || prev_non_oof_is_word(out)
                {
                    push_space(ch == '\t', out);
                }
            } else if is_cjk_closing_punct(ch) && not_break_all {
                if let Some(ws_idx) = word_start.take() {
                    push_word(&text[ws_idx..idx + ch.len_utf8()], out);
                } else if !try_attach_char_to_last_atom(
                    out,
                    ch,
                    font_size,
                    weight,
                    family,
                    letter_spacing_px,
                ) {
                    word_start = Some(idx);
                }
            } else if is_cjk_opening_punct(ch) && not_break_all {
                if let Some(ws_idx) = word_start
                    && !text[ws_idx..idx].chars().all(is_cjk_opening_punct)
                {
                    push_word(&text[ws_idx..idx], out);
                    word_start = Some(idx);
                } else if word_start.is_none() {
                    word_start = Some(idx);
                }
            } else if is_cjk_char(ch)
                && word_break != mango_css::values::WordBreak::KeepAll
                && not_break_all
            {
                if let Some(ws_idx) = word_start.take() {
                    if !text[ws_idx..idx].chars().all(is_cjk_opening_punct) {
                        push_word(&text[ws_idx..idx], out);
                        push_word(&text[idx..idx + ch.len_utf8()], out);
                    } else {
                        push_word(&text[ws_idx..idx + ch.len_utf8()], out);
                    }
                } else {
                    push_word(&text[idx..idx + ch.len_utf8()], out);
                }
            } else if crate::shaping::is_thai_char(ch)
                && word_break != mango_css::values::WordBreak::KeepAll
            {
                let is_syllable_boundary = if let Some(ws_idx) = word_start
                    && let Some(prev) = text[ws_idx..idx].chars().last()
                {
                    matches!(ch, '\u{0E40}'..='\u{0E44}')
                        || (matches!(ch, '\u{0E01}'..='\u{0E2E}')
                            && matches!(prev, '\u{0E30}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}'))
                } else {
                    false
                };
                if is_syllable_boundary && let Some(ws_idx) = word_start.take() {
                    push_word(&text[ws_idx..idx], out);
                }
                if word_start.is_none() {
                    word_start = Some(idx);
                }
            } else if is_combining_mark(ch) {
                if word_start.is_none()
                    && !try_attach_char_to_last_atom(
                        out,
                        ch,
                        font_size,
                        weight,
                        family,
                        letter_spacing_px,
                    )
                {
                    word_start = Some(idx);
                }
            } else if word_start.is_none() {
                word_start = Some(idx);
            }
        }
    }

    if let Some(ws_idx) = word_start {
        push_word(&text[ws_idx..], out);
    }
}

#[inline]
fn prev_non_oof_is_not_space(out: &[InlineAtom], default: bool) -> bool {
    out.iter()
        .rev()
        .find(|a| !matches!(a.kind, InlineAtomKind::OutOfFlow(_)))
        .map(|a| !a.is_space())
        .unwrap_or(default)
}

#[inline]
fn prev_non_oof_is_word(out: &[InlineAtom]) -> bool {
    out.iter()
        .rev()
        .find(|a| !matches!(a.kind, InlineAtomKind::OutOfFlow(_)))
        .map(|a| !a.is_space() && !matches!(a.kind, InlineAtomKind::LineBreak { .. }))
        .unwrap_or(false)
}

fn try_attach_char_to_last_atom(
    out: &mut [InlineAtom],
    ch: char,
    font_size: f32,
    weight: mango_paint::FontWeight,
    family: mango_paint::FontFamily,
    letter_spacing_px: f32,
) -> bool {
    let Some(last_atom) = out.last_mut() else {
        return false;
    };
    let InlineAtomKind::Text { text, is_space } = &mut last_atom.kind else {
        return false;
    };
    if *is_space {
        return false;
    }
    *text = format!("{}{}", text, ch).into();
    last_atom.width = measure_text_width_with_style_and_spacing(
        text,
        font_size,
        weight,
        family,
        letter_spacing_px,
    );
    true
}
