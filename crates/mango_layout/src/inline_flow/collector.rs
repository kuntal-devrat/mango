use std::sync::Arc;

use mango_core::{EdgeSizes, Point, Rect};
use mango_css::computed::ComputedStyle;

use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::float::FloatContext;

use super::atom::{InlineAtom, InlineAtomKind};
use super::metrics::measure_text_width_with_style_and_spacing;
use super::shaping::{
    font_family_for, font_weight_for, is_cjk_char, is_cjk_closing_punct, is_cjk_opening_punct,
    is_combining_mark, used_line_height,
};

fn reset_box_for_layout(b: &mut LayoutBox) {
    b.dimensions.content.origin = Point::ZERO;
    b.static_position = None;
    for child in &mut b.children {
        reset_box_for_layout(child);
    }
}

pub(crate) fn collect_inline_atoms(
    box_node: &LayoutBox,
    out: &mut Vec<InlineAtom>,
    link_target: Option<&str>,
    link_frame: Option<&str>,
    container_width: f32,
    container_height: f32,
    active_bidi_override: Option<mango_css::values::UnicodeBidi>,
) {
    collect_inline_atoms_internal(
        box_node,
        out,
        link_target,
        link_frame,
        container_width,
        container_height,
        None,
        None,
        active_bidi_override,
    );
}

fn collect_inline_atoms_internal(
    box_node: &LayoutBox,
    out: &mut Vec<InlineAtom>,
    link_target: Option<&str>,
    link_frame: Option<&str>,
    container_width: f32,
    container_height: f32,
    owner_inline_id: Option<mango_html::dom::NodeId>,
    positioned_inline_style: Option<&Arc<ComputedStyle>>,
    active_bidi_override: Option<mango_css::values::UnicodeBidi>,
) {
    let mut memory_trace = crate::LayoutMemTrace::new("collect_inline_atom_node", box_node);
    let next_owner_id = if box_node.box_type == BoxType::InlineNode {
        box_node.node_id.or(owner_inline_id)
    } else {
        owner_inline_id
    };
    let next_pos_style = if box_node.box_type == BoxType::InlineNode
        && box_node
            .style
            .as_ref()
            .map(|s| s.position != mango_css::values::Position::Static)
            .unwrap_or(false)
    {
        box_node.style.as_ref()
    } else {
        positioned_inline_style
    };

    let mut style = box_node
        .style
        .clone()
        .unwrap_or_else(|| Arc::new(ComputedStyle::default()));

    let current_bidi_override = match style.unicode_bidi {
        mango_css::values::UnicodeBidi::BidiOverride
        | mango_css::values::UnicodeBidi::IsolateOverride => Some(style.unicode_bidi),
        mango_css::values::UnicodeBidi::Isolate | mango_css::values::UnicodeBidi::Plaintext => None,
        mango_css::values::UnicodeBidi::Normal | mango_css::values::UnicodeBidi::Embed => {
            active_bidi_override
        }
    };

    if let Some(pos_style) = next_pos_style {
        if matches!(box_node.box_type, BoxType::TextNode(_)) {
            let mut merged = (*style).clone();
            merged.position = pos_style.position;
            merged.top = pos_style.top;
            merged.bottom = pos_style.bottom;
            merged.left = pos_style.left;
            merged.right = pos_style.right;
            merged.z_index = pos_style.z_index;
            if let Some(bidi_override) = current_bidi_override {
                merged.unicode_bidi = bidi_override;
            }
            style = Arc::new(merged);
        } else if let Some(bidi_override) = current_bidi_override {
            if style.unicode_bidi != bidi_override {
                let mut merged = (*style).clone();
                merged.unicode_bidi = bidi_override;
                style = Arc::new(merged);
            }
        }
    } else if let Some(bidi_override) = current_bidi_override {
        if style.unicode_bidi != bidi_override {
            let mut merged = (*style).clone();
            merged.unicode_bidi = bidi_override;
            style = Arc::new(merged);
        }
    }
    memory_trace.checkpoint("atom_style_resolved");
    if style.float != mango_css::values::Float::None {
        let box_clone = box_node.clone();
        out.push(InlineAtom {
            kind: InlineAtomKind::Float(Box::new(box_clone)),
            style: style.clone(),
            width: 0.0,
            height: 0.0,
            link_target: link_target.map(smol_str::SmolStr::new),
            link_frame: link_frame.map(smol_str::SmolStr::new),
            owner_inline_id: next_owner_id,
        });
        return;
    }
    // `position` is not inherited. Text nodes can carry a cloned computed
    // style from an absolutely positioned ancestor, but the text still
    // participates in that ancestor's inline formatting context. Only an
    // actual element box is out-of-flow here.
    if !matches!(box_node.box_type, BoxType::TextNode(_))
        && matches!(
            style.position,
            mango_css::values::Position::Absolute | mango_css::values::Position::Fixed
        )
    {
        let mut box_clone = box_node.clone();
        box_clone.containing_inline_id = next_owner_id;
        box_clone.positioned_inline_style = next_pos_style.cloned();
        out.push(InlineAtom {
            kind: InlineAtomKind::OutOfFlow(Box::new(box_clone)),
            style: style.clone(),
            width: 0.0,
            height: 0.0,
            link_target: None,
            link_frame: None,
            owner_inline_id: next_owner_id,
        });
        return;
    }
    if box_node.tag_name.as_deref() == Some("br") {
        let line_height =
            used_line_height(&style, font_family_for(&style), font_weight_for(&style));
        out.push(InlineAtom {
            kind: InlineAtomKind::LineBreak { is_br: true },
            style: style.clone(),
            width: 0.0,
            height: line_height,
            link_target: None,
            link_frame: None,
            owner_inline_id: next_owner_id,
        });
        return;
    }

    let current_link = box_node.link_target.as_deref().or(link_target);
    let current_frame = box_node.link_frame.as_deref().or(link_frame);
    let current_link_smol = current_link.map(smol_str::SmolStr::new);
    let current_frame_smol = current_frame.map(smol_str::SmolStr::new);

    if box_node.tag_name.as_deref() == Some("wbr") {
        out.push(InlineAtom {
            kind: InlineAtomKind::WordBreakOpportunity,
            style: style.clone(),
            width: 0.0,
            height: 0.0,
            link_target: current_link_smol.clone(),
            link_frame: current_frame_smol.clone(),
            owner_inline_id: next_owner_id,
        });
        return;
    }

    match &box_node.box_type {
        BoxType::TextNode(raw_text) => {
            let font_size = style.font_size;
            let weight = font_weight_for(&style);
            let family = font_family_for(&style);
            let line_height = used_line_height(&style, family, weight);
            memory_trace.checkpoint("atom_font_metrics");

            // Most page text uses `text-transform: none`. Keep that path
            // borrowed; allocating a String per DOM text node adds up on
            // documents with thousands of small inline runs.
            let transformed_text = match style.text_transform {
                mango_css::values::TextTransform::None => {
                    std::borrow::Cow::Borrowed(raw_text.as_str())
                }
                _ => std::borrow::Cow::Owned(style.text_transform.apply(raw_text)),
            };
            let shaped_text = if transformed_text
                .chars()
                .any(crate::shaping::is_complex_char)
            {
                std::borrow::Cow::Owned(crate::shaping::shape_complex_script(&transformed_text))
            } else {
                transformed_text
            };
            memory_trace.checkpoint("atom_text_transformed");
            let text = &shaped_text;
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

            let push_word = |word: String, out: &mut Vec<InlineAtom>| {
                if word.is_empty() {
                    return;
                }
                if style.word_break() == mango_css::values::WordBreak::BreakAll {
                    for c in word.chars() {
                        let c_str = c.to_string();
                        let w = measure_text_width_with_style_and_spacing(
                            &c_str,
                            font_size,
                            weight,
                            family,
                            letter_spacing_px,
                        );
                        out.push(InlineAtom {
                            kind: InlineAtomKind::Text {
                                text: c_str.into(),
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
                        &word,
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

            let mut current_word = String::new();
            for ch in text.chars() {
                let char_trace = raw_text.len() <= 64 && memory_trace.is_enabled();
                let char_started = char_trace.then(std::time::Instant::now);
                let char_rss_before = if char_trace {
                    crate::process_rss_kib()
                } else {
                    0
                };
                if ch == '\u{00AD}' {
                    if style.hyphens() != mango_css::values::Hyphens::None {
                        push_word(std::mem::take(&mut current_word), out);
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
                    continue;
                } else if ch == '\u{200B}' {
                    push_word(std::mem::take(&mut current_word), out);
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
                    push_word(std::mem::take(&mut current_word), out);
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
                    } else if out
                        .iter()
                        .rev()
                        .find(|a| !matches!(a.kind, InlineAtomKind::OutOfFlow(_)))
                        .map(|a| !a.is_space())
                        .unwrap_or(true)
                    {
                        let space_w = (measure_text_width_with_style_and_spacing(
                            " ",
                            font_size,
                            weight,
                            family,
                            letter_spacing_px,
                        ) + word_spacing_px)
                            .max(0.0);
                        out.push(InlineAtom {
                            kind: InlineAtomKind::Text {
                                text: " ".into(),
                                is_space: true,
                            },
                            style: style.clone(),
                            width: space_w,
                            height: line_height,
                            link_target: current_link_smol.clone(),
                            link_frame: current_frame_smol.clone(),
                            owner_inline_id: next_owner_id,
                        });
                    }
                } else if ch.is_ascii_whitespace() {
                    push_word(std::mem::take(&mut current_word), out);
                    if ws == mango_css::values::WhiteSpace::BreakSpaces {
                        let space_char = if ch == '\t' { "    " } else { " " };
                        let space_w = (measure_text_width_with_style_and_spacing(
                            space_char,
                            font_size,
                            weight,
                            family,
                            letter_spacing_px,
                        ) + word_spacing_px)
                            .max(0.0);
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
                    } else if preserve_spaces
                        || out
                            .iter()
                            .rev()
                            .find(|a| !matches!(a.kind, InlineAtomKind::OutOfFlow(_)))
                            .map(|a| {
                                !a.is_space() && !matches!(a.kind, InlineAtomKind::LineBreak { .. })
                            })
                            .unwrap_or(false)
                    {
                        let space_char = if ch == '\t' { "    " } else { " " };
                        let space_w = (measure_text_width_with_style_and_spacing(
                            space_char,
                            font_size,
                            weight,
                            family,
                            letter_spacing_px,
                        ) + word_spacing_px)
                            .max(0.0);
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
                    }
                } else if is_cjk_closing_punct(ch)
                    && style.word_break() != mango_css::values::WordBreak::BreakAll
                {
                    // CJK closing punctuation cannot begin a line. Attach to current word or previous atom if possible.
                    if !current_word.is_empty() {
                        current_word.push(ch);
                        push_word(std::mem::take(&mut current_word), out);
                    } else if let Some(last_atom) = out.last_mut() {
                        if let InlineAtomKind::Text { text, is_space } = &mut last_atom.kind {
                            if !*is_space {
                                *text = format!("{}{}", text, ch).into();
                                last_atom.width = measure_text_width_with_style_and_spacing(
                                    text,
                                    font_size,
                                    weight,
                                    family,
                                    letter_spacing_px,
                                );
                            } else {
                                current_word.push(ch);
                            }
                        } else {
                            current_word.push(ch);
                        }
                    } else {
                        current_word.push(ch);
                    }
                } else if is_cjk_opening_punct(ch)
                    && style.word_break() != mango_css::values::WordBreak::BreakAll
                {
                    // CJK opening punctuation cannot end a line. It must attach to the following character.
                    if !current_word.is_empty() && !current_word.chars().all(is_cjk_opening_punct) {
                        push_word(std::mem::take(&mut current_word), out);
                    }
                    current_word.push(ch);
                } else if is_cjk_char(ch)
                    && style.word_break() != mango_css::values::WordBreak::KeepAll
                    && style.word_break() != mango_css::values::WordBreak::BreakAll
                {
                    // In CJK scripts (Chinese, Japanese, Korean), characters break across lines freely.
                    if !current_word.is_empty() && !current_word.chars().all(is_cjk_opening_punct) {
                        push_word(std::mem::take(&mut current_word), out);
                    }
                    current_word.push(ch);
                    push_word(std::mem::take(&mut current_word), out);
                } else if crate::shaping::is_thai_char(ch)
                    && style.word_break() != mango_css::values::WordBreak::KeepAll
                {
                    let is_syllable_boundary = if let Some(prev) = current_word.chars().last() {
                        matches!(ch, '\u{0E40}'..='\u{0E44}')
                            || (matches!(ch, '\u{0E01}'..='\u{0E2E}')
                                && (matches!(prev, '\u{0E30}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}')))
                    } else {
                        false
                    };
                    if is_syllable_boundary {
                        push_word(std::mem::take(&mut current_word), out);
                    }
                    current_word.push(ch);
                } else if is_combining_mark(ch) {
                    // Combining marks must attach to the current word or previous atom
                    if !current_word.is_empty() {
                        current_word.push(ch);
                    } else if let Some(last_atom) = out.last_mut() {
                        if let InlineAtomKind::Text { text, is_space } = &mut last_atom.kind {
                            if !*is_space {
                                *text = format!("{}{}", text, ch).into();
                                last_atom.width = measure_text_width_with_style_and_spacing(
                                    text,
                                    font_size,
                                    weight,
                                    family,
                                    letter_spacing_px,
                                );
                            } else {
                                current_word.push(ch);
                            }
                        } else {
                            current_word.push(ch);
                        }
                    } else {
                        current_word.push(ch);
                    }
                } else {
                    current_word.push(ch);
                }
                if raw_text.len() <= 64 {
                    if char_trace {
                        let char_rss_after = crate::process_rss_kib();
                        let char_delta_kib = char_rss_after as isize - char_rss_before as isize;
                        let char_elapsed = char_started
                            .map(|started| started.elapsed())
                            .unwrap_or_default();
                        if char_delta_kib >= 2048
                            || char_elapsed >= std::time::Duration::from_millis(100)
                        {
                            log::debug!(
                                "[INLINE CHAR TRACE] char=U+{:04X} delta={} KiB elapsed={:?}",
                                ch as u32,
                                char_delta_kib,
                                char_elapsed
                            );
                        }
                    }
                    memory_trace.checkpoint("atom_text_char");
                }
            }

            push_word(current_word, out);
            memory_trace.checkpoint("atom_text_split");
        }

        BoxType::InlineNode
            if box_node.tag_name.as_deref() == Some("ruby")
                || box_node
                    .style
                    .as_ref()
                    .map(|s| s.display == mango_css::values::Display::Ruby)
                    .unwrap_or(false) =>
        {
            collect_ruby_atoms(
                box_node,
                out,
                current_link,
                current_frame,
                container_width,
                container_height,
                next_owner_id,
            );
        }

        BoxType::InlineNode => {
            let font_size = style.font_size;
            let root_font_size = style.root_font_size;
            let (vp_w, _) = mango_css::get_current_viewport();
            let lead_spacing = style
                .margin_left
                .to_px_with_viewport(font_size, root_font_size, container_width, vp_w)
                .max(0.0)
                + style.border_left_width.max(0.0)
                + style
                    .padding_left
                    .to_px_with_viewport(font_size, root_font_size, container_width, vp_w)
                    .max(0.0);
            if lead_spacing > 0.0 {
                out.push(InlineAtom {
                    kind: InlineAtomKind::Spacing,
                    style: style.clone(),
                    width: lead_spacing,
                    height: 0.0,
                    link_target: current_link_smol.clone(),
                    link_frame: current_frame_smol.clone(),
                    owner_inline_id: next_owner_id,
                });
            }

            for child in &box_node.children {
                collect_inline_atoms_internal(
                    child,
                    out,
                    current_link,
                    current_frame,
                    container_width,
                    container_height,
                    next_owner_id,
                    next_pos_style,
                    current_bidi_override,
                );
            }

            let trail_spacing = style
                .padding_right
                .to_px_with_viewport(font_size, root_font_size, container_width, vp_w)
                .max(0.0)
                + style.border_right_width.max(0.0)
                + style
                    .margin_right
                    .to_px_with_viewport(font_size, root_font_size, container_width, vp_w)
                    .max(0.0);
            if trail_spacing > 0.0 {
                out.push(InlineAtom {
                    kind: InlineAtomKind::Spacing,
                    style: style.clone(),
                    width: trail_spacing,
                    height: 0.0,
                    link_target: current_link_smol.clone(),
                    link_frame: current_frame_smol.clone(),
                    owner_inline_id: next_owner_id,
                });
            } else if box_node.children.is_empty() && lead_spacing <= 0.0 && next_owner_id.is_some() {
                let mut empty_box = box_node.clone();
                empty_box.dimensions.content.size.width = 0.0;
                empty_box.dimensions.content.size.height = 0.0;
                out.push(InlineAtom {
                    kind: InlineAtomKind::AtomicBox(Box::new(empty_box)),
                    style: style.clone(),
                    width: 0.0,
                    height: 0.0,
                    link_target: current_link_smol.clone(),
                    link_frame: current_frame_smol.clone(),
                    owner_inline_id: next_owner_id,
                });
            }
        }

        BoxType::InlineBlock
        | BoxType::ReplacedElement { .. }
        | BoxType::IFrame { .. }
        | BoxType::Video { .. }
        | BoxType::Audio { .. }
        | BoxType::Canvas { .. } => {
            let mut box_clone = box_node.clone();
            reset_box_for_layout(&mut box_clone);
            let cb = Dimensions {
                content: Rect::new(0.0, 0.0, container_width, container_height),
                padding: EdgeSizes::ZERO,
                border: EdgeSizes::ZERO,
                margin: EdgeSizes::ZERO,
                ..Default::default()
            };
            let mut inner_float_ctx = FloatContext::new();
            crate::block_flow::layout_block(&mut box_clone, &cb, &mut inner_float_ctx);

            let outer_w = box_clone.dimensions.margin_box().width();
            let outer_h = box_clone.dimensions.margin_box().height();

            out.push(InlineAtom {
                kind: InlineAtomKind::AtomicBox(Box::new(box_clone)),
                style: style.clone(),
                width: outer_w,
                height: outer_h,
                link_target: current_link_smol.clone(),
                link_frame: current_frame_smol.clone(),
                owner_inline_id: next_owner_id,
            });
        }

        BoxType::BlockNode => {
            // CSS 2.1 §9.2.1.1 IB-split: A block inside an inline forces a line break before and after,
            // occupying its own line. Per CSS Position 3 §2.1, the block itself is not part of the inline box.
            while let Some(last) = out.last() {
                if last.is_space() {
                    out.pop();
                } else {
                    break;
                }
            }
            if !out.is_empty()
                && !matches!(
                    out.last().map(|a| &a.kind),
                    Some(InlineAtomKind::LineBreak { .. })
                )
            {
                out.push(InlineAtom {
                    kind: InlineAtomKind::LineBreak { is_br: false },
                    style: style.clone(),
                    width: 0.0,
                    height: 0.0,
                    link_target: None,
                    link_frame: None,
                    owner_inline_id: None,
                });
            }

            let mut box_clone = box_node.clone();
            reset_box_for_layout(&mut box_clone);
            let cb = Dimensions {
                content: Rect::new(0.0, 0.0, container_width, container_height),
                padding: EdgeSizes::ZERO,
                border: EdgeSizes::ZERO,
                margin: EdgeSizes::ZERO,
                ..Default::default()
            };
            let mut inner_float_ctx = FloatContext::new();
            crate::block_flow::layout_block(&mut box_clone, &cb, &mut inner_float_ctx);

            let outer_w = box_clone.dimensions.margin_box().width();
            let outer_h = box_clone.dimensions.margin_box().height();

            out.push(InlineAtom {
                kind: InlineAtomKind::AtomicBox(Box::new(box_clone)),
                style: style.clone(),
                width: outer_w,
                height: outer_h,
                link_target: current_link_smol.clone(),
                link_frame: current_frame_smol.clone(),
                owner_inline_id: None,
            });

            out.push(InlineAtom {
                kind: InlineAtomKind::LineBreak { is_br: false },
                style: style.clone(),
                width: 0.0,
                height: 0.0,
                link_target: None,
                link_frame: None,
                owner_inline_id: None,
            });
        }

        _ => {}
    }
}

pub(crate) use super::ruby::collect_ruby_atoms;
