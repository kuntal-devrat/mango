use std::sync::Arc;

use mango_core::{EdgeSizes, Rect};
use mango_css::values::{
    Direction, Length, LineClamp, Position, TextAlign, TextTransform, TextWrap, UnicodeBidi,
    VerticalAlign, WhiteSpace, WritingMode,
};

use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::float::FloatContext;

use super::atom::{InlineAtom, InlineAtomKind, PooledAtomVec};
use super::collector::collect_inline_atoms;
use super::line::{finalize_line, measure_line_height, split_overflow_text, try_auto_hyphenate};
use super::metrics::{
    compute_balanced_line_width, measure_text_width, measure_text_width_with_style,
    measure_text_width_with_style_and_spacing,
};
use super::shaping::{font_family_for, font_weight_for, style_font_metrics};
use super::vertical::layout_vertical_inline_children;

enum InlineLineSink<'a> {
    Materialize(&'a mut Vec<LayoutBox>),
    MeasureOnly,
}

impl<'a> InlineLineSink<'a> {
    #[inline]
    fn is_measure_only(&self) -> bool {
        matches!(self, Self::MeasureOnly)
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn emit_line(
        &mut self,
        line_atoms: &[InlineAtom],
        line_x: f32,
        available_width: f32,
        current_y: f32,
        text_align: TextAlign,
        is_last_line: bool,
        block_start_x: f32,
        container_style: Option<&mango_css::computed::ComputedStyle>,
    ) -> f32 {
        match self {
            Self::Materialize(out) => finalize_line(
                line_atoms,
                line_x,
                available_width,
                current_y,
                text_align,
                out,
                is_last_line,
                block_start_x,
                container_style,
            ),
            Self::MeasureOnly => measure_line_height(line_atoms, container_style),
        }
    }

    #[inline]
    fn push_box(&mut self, b: LayoutBox) {
        if let Self::Materialize(out) = self {
            out.push(b);
        }
    }

    fn apply_max_lines_ellipsis(&mut self, layout_width: f32) {
        let Self::Materialize(positioned_boxes) = self else {
            return;
        };
        if let Some(last_box) = positioned_boxes.last_mut()
            && let BoxType::TextNode(t) = &mut last_box.box_type
            && !t.ends_with('…')
        {
            // Text payloads are interned, so the ellipsis produces a
            // new atom rather than mutating in place.
            *t = mango_core::Atom::from(format!("{t}…"));
            if let Some(st) = &last_box.style {
                let font_size = st.font_size;
                let weight = font_weight_for(st);
                let family = font_family_for(st);
                let letter_spacing_px = st.letter_spacing().to_px(font_size, 16.0, layout_width);
                last_box.dimensions.content.size.width = measure_text_width_with_style_and_spacing(
                    t,
                    font_size,
                    weight,
                    family,
                    letter_spacing_px,
                );
            }
        }
    }
}

fn resolve_inline_container_params(
    container: &LayoutBox,
    base_width: f32,
    base_height: f32,
) -> (f32, TextAlign, f32, WritingMode, usize, f32) {
    let mut container_width = base_width;
    if container
        .style
        .as_ref()
        .is_some_and(|s| s.overflow_y == mango_css::values::Overflow::Scroll)
    {
        container_width = (container_width - 6.0).max(0.0);
    }
    let text_align = container
        .style
        .as_ref()
        .map(|s| match s.text_align {
            TextAlign::Start => {
                if s.direction == mango_css::values::Direction::Rtl {
                    TextAlign::Right
                } else {
                    TextAlign::Left
                }
            }
            TextAlign::End => {
                if s.direction == mango_css::values::Direction::Rtl {
                    TextAlign::Left
                } else {
                    TextAlign::Right
                }
            }
            other => other,
        })
        .unwrap_or(TextAlign::Left);

    let mut container_height = if base_height > 0.0 {
        base_height
    } else if let Some(style) = &container.style {
        let font_size = style.font_size;
        let root_font_size = style.root_font_size;
        let (_, vp_h) = mango_css::get_current_viewport();
        let h = style
            .height
            .to_px_with_viewport(font_size, root_font_size, vp_h, vp_h);
        if h > 0.0 {
            h
        } else {
            let max_h = style
                .max_height
                .to_px_with_viewport(font_size, root_font_size, vp_h, vp_h);
            if max_h > 0.0 && style.max_height != mango_css::values::Length::Auto {
                max_h
            } else {
                0.0
            }
        }
    } else {
        0.0
    };
    if container
        .style
        .as_ref()
        .is_some_and(|s| s.overflow_x == mango_css::values::Overflow::Scroll)
    {
        container_height = (container_height - 6.0).max(0.0);
    }

    let writing_mode = container
        .style
        .as_ref()
        .map(|s| s.writing_mode)
        .unwrap_or(WritingMode::HorizontalTb);

    let col_count_opt = container.style.as_ref().and_then(|s| s.column_count());
    let col_width_opt = container.style.as_ref().and_then(|s| s.column_width());
    let font_size = container
        .style
        .as_ref()
        .map(|s| s.font_size)
        .unwrap_or(16.0);
    let gap = container
        .style
        .as_ref()
        .map(|s| s.column_gap().to_px(font_size, 16.0, container_width))
        .unwrap_or(0.0);
    let resolved_cols = match (col_count_opt, col_width_opt) {
        (Some(c), Some(w_len)) => {
            let w_px = w_len.to_px(font_size, 16.0, container_width);
            if w_px > 0.0 {
                let max_cols = ((container_width + gap) / (w_px + gap)).floor().max(1.0) as usize;
                c.min(max_cols).max(1)
            } else {
                c.max(1)
            }
        }
        (Some(c), None) => c.max(1),
        (None, Some(w_len)) => {
            let w_px = w_len.to_px(font_size, 16.0, container_width);
            if w_px > 0.0 {
                ((container_width + gap) / (w_px + gap)).floor().max(1.0) as usize
            } else {
                1
            }
        }
        (None, None) => 1,
    };

    (
        container_width,
        text_align,
        container_height,
        writing_mode,
        resolved_cols,
        gap,
    )
}

struct SingleTextLineResult {
    offset_x: f32,
    rel_y: f32,
    width: f32,
    natural_h: f32,
    line_height: f32,
}

fn try_fast_single_text_line(
    container: &LayoutBox,
    container_width: f32,
    writing_mode: WritingMode,
    resolved_cols: usize,
    text_align: TextAlign,
) -> Option<SingleTextLineResult> {
    if writing_mode != WritingMode::HorizontalTb
        || resolved_cols != 1
        || container.children.len() != 1
    {
        return None;
    }
    let is_list_item = container
        .style
        .as_ref()
        .is_some_and(|s| s.display == mango_css::values::Display::ListItem)
        || container.tag_name.as_deref() == Some("li");
    if is_list_item {
        return None;
    }

    let child = &container.children[0];
    let BoxType::TextNode(ref text_atom) = child.box_type else {
        return None;
    };
    let raw = text_atom.as_str();
    if raw.is_empty()
        || !raw.is_ascii()
        || raw.starts_with(' ')
        || raw.ends_with(' ')
        || raw.contains("  ")
        || raw.bytes().any(|b| matches!(b, b'\n' | b'\r' | b'\t'))
    {
        return None;
    }

    let s = child.style.as_deref().or(container.style.as_deref())?;
    if s.text_transform != TextTransform::None
        || s.white_space != WhiteSpace::Normal
        || matches!(
            s.unicode_bidi,
            UnicodeBidi::BidiOverride | UnicodeBidi::IsolateOverride
        )
        || s.direction != Direction::Ltr
        || s.word_spacing() != Length::Px(0.0)
        || s.vertical_align != VerticalAlign::Baseline
        || s.position != Position::Static
        || s.text_wrap() == TextWrap::Balance
        || !matches!(s.line_clamp(), LineClamp::None)
    {
        return None;
    }

    if let Some(cs) = container.style.as_deref()
        && (cs.direction != Direction::Ltr
            || cs.text_indent() != Length::Px(0.0)
            || cs.text_wrap() == TextWrap::Balance
            || !matches!(cs.line_clamp(), LineClamp::None))
    {
        return None;
    }

    let run_m = style_font_metrics(s);
    let letter_spacing_px = s.letter_spacing().to_px(s.font_size, 16.0, container_width);
    let w = measure_text_width_with_style_and_spacing(
        raw,
        s.font_size,
        run_m.weight,
        run_m.family,
        letter_spacing_px,
    );
    if w > container_width - 0.05 {
        return None;
    }

    let strut_m = container
        .style
        .as_deref()
        .map(style_font_metrics)
        .unwrap_or(run_m);
    let run_nat_h = run_m.ascent + run_m.descent;
    let run_half_leading = (run_m.line_height - run_nat_h) / 2.0;
    let strut_nat_h = strut_m.ascent + strut_m.descent;
    let strut_half_leading = (strut_m.line_height - strut_nat_h) / 2.0;
    let max_above = (strut_half_leading + strut_m.ascent).max(run_half_leading + run_m.ascent);
    let max_below = (strut_half_leading + strut_m.descent).max(run_half_leading + run_m.descent);
    let line_height = (max_above + max_below).max(run_m.line_height).max(1.0);

    let offset_x = match text_align {
        TextAlign::Center => ((container_width - w) / 2.0).max(0.0),
        TextAlign::End | TextAlign::Right => (container_width - w).max(0.0),
        _ => 0.0,
    };

    Some(SingleTextLineResult {
        offset_x,
        rel_y: max_above - run_m.ascent,
        width: w,
        natural_h: run_nat_h,
        line_height,
    })
}

/// Measures the used inline height of `container` at `(content_width, content_height)` without
/// cloning or allocating fragment `LayoutBox`es. Returns `None` if layout requires mutating
/// inline-block/float/OOF/multicol/vertical-mode children.
pub fn measure_inline_children_height_readonly(
    container: &LayoutBox,
    content_width: f32,
    content_height: f32,
) -> Option<f32> {
    let (container_width, text_align, resolved_container_h, writing_mode, resolved_cols, gap) =
        resolve_inline_container_params(container, content_width, content_height);
    if matches!(
        writing_mode,
        WritingMode::VerticalRl | WritingMode::VerticalLr
    ) || resolved_cols > 1
    {
        return None;
    }
    if let Some(fast) = try_fast_single_text_line(
        container,
        container_width,
        writing_mode,
        resolved_cols,
        text_align,
    ) {
        return Some(fast.line_height);
    }
    let mut dummy_floats = FloatContext::new();
    let mut sink = InlineLineSink::MeasureOnly;
    layout_inline_children_core(
        container,
        &container.children,
        0.0,
        0.0,
        container_width,
        resolved_container_h,
        resolved_cols,
        gap,
        text_align,
        &mut dummy_floats,
        &mut sink,
    )
    .map(|(h, _, _)| h)
}

/// Executes inline formatting context layout for the children of a block container.
///
/// Converts the inline children into positioned line boxes, breaking lines at word boundaries
/// according to available width and applying horizontal text alignment.
pub fn layout_inline_children(container: &mut LayoutBox, float_ctx: &mut FloatContext) -> f32 {
    let (container_width, text_align, container_height, writing_mode, resolved_cols, gap) =
        resolve_inline_container_params(
            container,
            container.dimensions.content.width(),
            container.dimensions.content.height(),
        );

    if matches!(
        writing_mode,
        WritingMode::VerticalRl | WritingMode::VerticalLr
    ) {
        if container.dimensions.content.size.height == 0.0 && container_height > 0.0 {
            container.dimensions.content.size.height = container_height;
        }
        return layout_vertical_inline_children(container, float_ctx, writing_mode);
    }

    let container_x = container.dimensions.content.x();
    let container_y = container.dimensions.content.y();

    if !float_ctx.has_floats()
        && let Some(fast) = try_fast_single_text_line(
            container,
            container_width,
            writing_mode,
            resolved_cols,
            text_align,
        )
    {
        let container_style = container.style.clone();
        let child = &mut container.children[0];
        if child.style.is_none() {
            child.style = container_style;
        }
        child.node_id = None;
        child.dimensions = Dimensions {
            content: Rect::new(
                container_x + fast.offset_x,
                container_y + fast.rel_y,
                fast.width,
                fast.natural_h,
            ),
            padding: EdgeSizes::ZERO,
            border: EdgeSizes::ZERO,
            margin: EdgeSizes::ZERO,
            ..Default::default()
        };
        return fast.line_height;
    }

    // 1. Extract source children for inline formatting
    let source_children = std::mem::take(&mut container.children);
    let mut positioned_boxes = Vec::with_capacity(source_children.len().max(1));
    let mut sink = InlineLineSink::Materialize(&mut positioned_boxes);
    let (mut total_height, target_col_h, has_atoms) = layout_inline_children_core(
        container,
        &source_children,
        container_x,
        container_y,
        container_width,
        container_height,
        resolved_cols,
        gap,
        text_align,
        float_ctx,
        &mut sink,
    )
    .expect("Materialize inline layout never aborts");

    if !has_atoms {
        container.children = positioned_boxes;
        return total_height;
    }

    resolve_inline_containing_blocks(
        container,
        &source_children,
        &mut positioned_boxes,
        writing_mode,
        float_ctx,
    );

    let layout_width = if resolved_cols > 1 {
        ((container_width - (resolved_cols - 1) as f32 * gap) / resolved_cols as f32).max(1.0)
    } else {
        container_width
    };
    if resolved_cols > 1 {
        positioned_boxes = super::multicol::fragment_multicol_inline_boxes(
            positioned_boxes,
            resolved_cols,
            target_col_h,
            container_y + total_height,
            container_x,
            container_y,
            layout_width,
            gap,
            container
                .style
                .as_ref()
                .map(|s| s.direction == mango_css::values::Direction::Rtl)
                .unwrap_or(false),
        );
        total_height = if container_height > 0.0 {
            container_height
        } else {
            (total_height / resolved_cols as f32).max(20.0)
        };
    }

    if let Some(fb) = float_ctx.max_bottom() {
        total_height = total_height.max((fb - container_y).max(0.0));
    }
    container.children = positioned_boxes;
    total_height
}

#[allow(clippy::too_many_arguments)]
fn layout_inline_children_core(
    container: &LayoutBox,
    source_children: &[LayoutBox],
    container_x: f32,
    container_y: f32,
    container_width: f32,
    container_height: f32,
    resolved_cols: usize,
    gap: f32,
    text_align: TextAlign,
    float_ctx: &mut FloatContext,
    sink: &mut InlineLineSink<'_>,
) -> Option<(f32, f32, bool)> {
    let (layout_width, target_col_h) = if resolved_cols > 1 {
        let col_w =
            ((container_width - (resolved_cols - 1) as f32 * gap) / resolved_cols as f32).max(1.0);
        let col_h = if container_height > 0.0 {
            container_height
        } else {
            0.0
        };
        (col_w, col_h)
    } else {
        (container_width, container_height)
    };

    // Collect all inline atoms from children (no synthetic spaces between TextNodes)
    let initial_bidi_override = container.style.as_ref().and_then(|s| match s.unicode_bidi {
        mango_css::values::UnicodeBidi::BidiOverride
        | mango_css::values::UnicodeBidi::IsolateOverride => Some(s.unicode_bidi),
        _ => None,
    });
    let mut atoms = PooledAtomVec::acquire();
    for child in source_children {
        collect_inline_atoms(
            child,
            &mut atoms,
            child.link_target.as_deref(),
            child.link_frame.as_deref(),
            layout_width,
            container_height,
            initial_bidi_override,
        );
    }
    if atoms.len() > 10_000 {
        let text_bytes: usize = atoms
            .iter()
            .map(|atom| match &atom.kind {
                InlineAtomKind::Text { text, .. } => text.len(),
                _ => 0,
            })
            .sum();
        log::debug!(
            "[INLINE LAYOUT] unusually large container tag={:?} children={} atoms={} text_bytes={}",
            container.tag_name.as_deref(),
            source_children.len(),
            atoms.len(),
            text_bytes
        );
    }

    // 1b. Prepend list marker atom if container is a list item
    let is_list_item = container.style.as_ref().map(|s| s.display)
        == Some(mango_css::values::Display::ListItem)
        || container.tag_name.as_deref() == Some("li");

    if is_list_item {
        let mut style = container.style.as_deref().cloned().unwrap_or_default();
        if let Some(c) = container
            .get_attribute("_mango_marker_color")
            .and_then(mango_css::values::Value::parse_color)
        {
            style.color = c;
        }

        let marker_str = if let Some(custom) = container.get_attribute("_mango_marker_content") {
            Some(custom.to_string())
        } else {
            match style.list_style_type {
                mango_css::values::ListStyleType::None => None,
                mango_css::values::ListStyleType::Disc => Some("• ".to_string()),
                mango_css::values::ListStyleType::Circle => Some("○ ".to_string()),
                mango_css::values::ListStyleType::Square => Some("▪ ".to_string()),
                mango_css::values::ListStyleType::Decimal => {
                    let idx = container
                        .get_attribute("_mango_list_index")
                        .or_else(|| container.get_attribute("value"))
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1);
                    Some(format!("{}. ", idx))
                }
                mango_css::values::ListStyleType::LowerAlpha => {
                    let idx = container
                        .get_attribute("_mango_list_index")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1);
                    let ch = (b'a' + (idx.saturating_sub(1) % 26) as u8) as char;
                    Some(format!("{}. ", ch))
                }
                mango_css::values::ListStyleType::UpperAlpha => {
                    let idx = container
                        .get_attribute("_mango_list_index")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1);
                    let ch = (b'A' + (idx.saturating_sub(1) % 26) as u8) as char;
                    Some(format!("{}. ", ch))
                }
                mango_css::values::ListStyleType::LowerRoman => {
                    let idx = container
                        .get_attribute("_mango_list_index")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1);
                    Some(format!(
                        "{}. ",
                        crate::style_tree::int_to_roman(idx as u32).to_lowercase()
                    ))
                }
                mango_css::values::ListStyleType::UpperRoman => {
                    let idx = container
                        .get_attribute("_mango_list_index")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1);
                    Some(format!("{}. ", crate::style_tree::int_to_roman(idx as u32)))
                }
            }
        };

        if let Some(m_text) = marker_str {
            let already_has_bullet = atoms
                .iter()
                .find_map(|a| match &a.kind {
                    InlineAtomKind::Text { text, .. } if !text.trim().is_empty() => {
                        let trimmed = text.trim_start();
                        Some(
                            trimmed.starts_with('•')
                                || trimmed.starts_with('\u{2022}')
                                || trimmed.starts_with('○')
                                || trimmed.starts_with('▪')
                                || trimmed.starts_with(&m_text),
                        )
                    }
                    _ => None,
                })
                .unwrap_or(false);

            if !already_has_bullet {
                let m_font_size = style.font_size;
                let m_w = measure_text_width(&m_text, m_font_size);
                let m_h = (m_font_size * 1.2).ceil();
                atoms.insert(
                    0,
                    InlineAtom {
                        kind: InlineAtomKind::Text {
                            text: m_text.into(),
                            is_space: false,
                        },
                        style: Arc::new(style),
                        width: m_w,
                        height: m_h,
                        link_target: None,
                        link_frame: None,
                        owner_inline_id: None,
                    },
                );
            }
        }
    }

    if atoms.is_empty() {
        if !sink.is_measure_only() {
            for sc in source_children {
                let is_oof = sc.style.as_ref().is_some_and(|s| {
                    matches!(
                        s.position,
                        mango_css::values::Position::Absolute | mango_css::values::Position::Fixed
                    )
                });
                if is_oof {
                    sink.push_box(sc.clone());
                }
            }
        }
        return Some((0.0, target_col_h, false));
    }

    if sink.is_measure_only()
        && atoms.iter().any(|a| {
            matches!(
                a.kind,
                InlineAtomKind::Float(_)
                    | InlineAtomKind::AtomicBox(_)
                    | InlineAtomKind::OutOfFlow(_)
            )
        })
    {
        return None;
    }

    // 2. Break atoms into lines
    let mut current_y = container_y;

    let is_container_rtl = container
        .style
        .as_ref()
        .map(|s| s.direction == mango_css::values::Direction::Rtl)
        .unwrap_or(false);

    let text_indent = container
        .style
        .as_ref()
        .map(|s| s.text_indent().to_px(s.font_size, 16.0, layout_width))
        .unwrap_or(0.0);
    let mut is_first_line = true;

    let text_wrap = container
        .style
        .as_ref()
        .map(|s| s.text_wrap())
        .unwrap_or(mango_css::values::TextWrap::Wrap);

    let balance_width = if text_wrap == mango_css::values::TextWrap::Balance && layout_width > 0.0 {
        compute_balanced_line_width(&atoms, layout_width)
    } else {
        None
    };

    let get_line_x_and_width = |min_x: f32, max_x: f32, is_first: bool| -> (f32, f32, f32) {
        let line_indent = if is_first { text_indent } else { 0.0 };
        let avail_w = (max_x - min_x - line_indent).max(0.0);
        let wrap_w = if let Some(bw) = balance_width {
            avail_w.min(bw)
        } else {
            avail_w
        };
        let start_x = if is_container_rtl {
            min_x
        } else {
            min_x + line_indent
        };
        (start_x, avail_w, wrap_w)
    };

    let max_lines = container
        .style
        .as_ref()
        .and_then(|s| match s.line_clamp() {
            mango_css::values::LineClamp::Lines(n) if n > 0 => Some(n as usize),
            _ => None,
        })
        .or_else(|| {
            atoms.first().and_then(|a| match a.style.line_clamp() {
                mango_css::values::LineClamp::Lines(n) if n > 0 => Some(n as usize),
                _ => None,
            })
        });
    let mut line_count = 0;
    let mut orphan_prevented = false;

    let mut line_atoms = PooledAtomVec::acquire();
    let mut line_width = 0.0;

    let mut atom_queue = atoms.into_queue();

    while let Some(atom) = atom_queue.pop_front() {
        if let InlineAtomKind::Float(mut float_box) = atom.kind {
            let container_dims = container.dimensions;
            crate::block_flow::layout_single_float(
                &mut float_box,
                &container_dims,
                current_y,
                float_ctx,
            );
            sink.push_box(*float_box);
            continue;
        }

        if let InlineAtomKind::LineBreak { is_br } = atom.kind {
            let (min_x, max_x) =
                float_ctx.available_span(current_y, atom.height, container_x, layout_width);
            let (line_x, available_width, _) = get_line_x_and_width(min_x, max_x, is_first_line);
            let block_start_x = if is_container_rtl { max_x } else { min_x };
            let line_h = sink.emit_line(
                &line_atoms,
                line_x,
                available_width,
                current_y,
                text_align,
                true,
                block_start_x,
                container.style.as_deref(),
            );
            let step_h = line_h.max(atom.height);
            if is_br && !sink.is_measure_only() {
                let mut br_box = LayoutBox::new(BoxType::InlineNode, Some(atom.style.clone()));
                br_box.node_id = atom.owner_inline_id;
                br_box.tag_name = Some("br".into());
                br_box.dimensions.content = Rect::new(line_x, current_y, 0.0, step_h);
                sink.push_box(br_box);
            }
            current_y += step_h;
            is_first_line = false;
            line_atoms.clear();
            line_width = 0.0;
            line_count += 1;
            if let Some(max) = max_lines
                && line_count >= max
            {
                break;
            }
            continue;
        }

        if matches!(atom.kind, InlineAtomKind::SoftHyphen) {
            line_atoms.push(atom);
            continue;
        }

        let atom_height = atom.height;
        let (mut min_x, mut max_x) =
            float_ctx.available_span(current_y, atom_height, container_x, layout_width);
        let (mut line_x, mut available_width, mut wrap_width) =
            get_line_x_and_width(min_x, max_x, is_first_line);

        // CSS 2.1 §9.5: If a line box is too small to contain any content due to floats, shift downward
        if line_atoms.is_empty()
            && (available_width <= 0.0
                || (atom.width > available_width
                    && float_ctx.has_floats_at(current_y, atom_height)))
            && let Some(next_y) = float_ctx.next_vertical_opportunity(current_y)
        {
            current_y = next_y;
            let (new_min, new_max) =
                float_ctx.available_span(current_y, atom_height, container_x, layout_width);
            min_x = new_min;
            max_x = new_max;
            let (lx, aw, ww) = get_line_x_and_width(min_x, max_x, is_first_line);
            line_x = lx;
            available_width = aw;
            wrap_width = ww;
        }

        let is_pre = matches!(
            atom.style.white_space,
            mango_css::values::WhiteSpace::Pre
                | mango_css::values::WhiteSpace::PreWrap
                | mango_css::values::WhiteSpace::BreakSpaces
        );
        // Discard leading space on a new line (unless pre/pre-wrap/break-spaces)
        if line_atoms.is_empty() && atom.is_space() && !is_pre {
            continue;
        }

        let is_nowrap = atom.style.white_space == mango_css::values::WhiteSpace::Nowrap;

        // Check overflow-wrap: break-word / anywhere or word-break: break-word
        let can_break_word = (atom.style.overflow_wrap()
            != mango_css::values::OverflowWrap::Normal
            || atom.style.word_break() == mango_css::values::WordBreak::BreakWord)
            && !is_nowrap;

        if can_break_word
            && (atom.width > wrap_width)
            && let InlineAtomKind::Text {
                text,
                is_space: false,
            } = &atom.kind
            && text.chars().count() > 1
            && wrap_width > 0.0
        {
            let mut chunks = split_overflow_text(
                text.as_str(),
                &atom.style,
                wrap_width,
                atom.height,
                atom.link_target.as_deref(),
                atom.link_frame.as_deref(),
                layout_width,
                atom.owner_inline_id,
            );
            if !chunks.is_empty() {
                let first = chunks.remove(0);
                for chk in chunks.into_iter().rev() {
                    atom_queue.push_front(chk);
                }
                atom_queue.push_front(first);
                continue;
            }
        }

        // Automatic hyphenation check
        let is_auto_hyphens =
            atom.style.hyphens() == mango_css::values::Hyphens::Auto && !is_nowrap;
        if is_auto_hyphens
            && (line_width + atom.width > wrap_width)
            && let InlineAtomKind::Text {
                text,
                is_space: false,
            } = &atom.kind
            && text.chars().count() >= 6
        {
            let (can_fit_here, remaining_w) = if line_atoms.is_empty() {
                (true, wrap_width)
            } else if wrap_width > line_width + 20.0 {
                (true, wrap_width - line_width)
            } else {
                (false, 0.0)
            };

            if can_fit_here
                && let Some((prefix, suffix)) =
                    try_auto_hyphenate(text.as_str(), &atom.style, remaining_w, container_width)
            {
                let hyphen_atom = InlineAtom {
                    kind: InlineAtomKind::Text {
                        text: format!("{}-", prefix).into(),
                        is_space: false,
                    },
                    style: atom.style.clone(),
                    width: remaining_w,
                    height: atom.height,
                    link_target: atom.link_target.clone(),
                    link_frame: atom.link_frame.clone(),
                    owner_inline_id: atom.owner_inline_id,
                };
                line_atoms.push(hyphen_atom);
                let block_start_x = if is_container_rtl { max_x } else { min_x };
                let line_h = sink.emit_line(
                    &line_atoms,
                    line_x,
                    available_width,
                    current_y,
                    text_align,
                    false,
                    block_start_x,
                    container.style.as_deref(),
                );
                current_y += line_h;
                is_first_line = false;
                line_atoms.clear();
                line_width = 0.0;
                line_count += 1;

                if let Some(max) = max_lines
                    && line_count >= max
                {
                    sink.apply_max_lines_ellipsis(container_width);
                    break;
                }

                let suffix_w = measure_text_width_with_style(
                    &suffix,
                    atom.style.font_size,
                    font_weight_for(&atom.style),
                    font_family_for(&atom.style),
                );
                let suffix_atom = InlineAtom {
                    kind: InlineAtomKind::Text {
                        text: suffix.into(),
                        is_space: false,
                    },
                    style: atom.style.clone(),
                    width: suffix_w,
                    height: atom.height,
                    link_target: atom.link_target,
                    link_frame: atom.link_frame,
                    owner_inline_id: atom.owner_inline_id,
                };
                atom_queue.push_front(suffix_atom);
                continue;
            }
        }

        if !line_atoms.is_empty() && !is_nowrap && (line_width + atom.width > wrap_width) {
            // CSS Text 4 §7: text-wrap: pretty orphan prevention
            if text_wrap == mango_css::values::TextWrap::Pretty && !orphan_prevented {
                let remaining_words = (!atom.is_space() as usize)
                    + atom_queue
                        .iter()
                        .take_while(|a| !matches!(a.kind, InlineAtomKind::LineBreak { .. }))
                        .filter(|a| !a.is_space())
                        .count();
                let current_words = line_atoms.iter().filter(|a| !a.is_space()).count();
                if remaining_words == 1 && current_words >= 2 {
                    if let Some(last_word_idx) = line_atoms.iter().rposition(|a| !a.is_space()) {
                        let pull_idx =
                            if last_word_idx > 0 && line_atoms[last_word_idx - 1].is_space() {
                                last_word_idx - 1
                            } else {
                                last_word_idx
                            };
                        let pulled: Vec<InlineAtom> = line_atoms.drain(pull_idx..).collect();
                        atom_queue.push_front(atom);
                        for p in pulled.into_iter().rev() {
                            atom_queue.push_front(p);
                        }
                        orphan_prevented = true;

                        let block_start_x = if is_container_rtl { max_x } else { min_x };
                        let line_h = sink.emit_line(
                            &line_atoms,
                            line_x,
                            available_width,
                            current_y,
                            text_align,
                            false,
                            block_start_x,
                            container.style.as_deref(),
                        );
                        current_y += line_h;
                        is_first_line = false;
                        line_atoms.clear();
                        line_width = 0.0;
                        line_count += 1;
                        continue;
                    }
                }
            }

            // Check if there was a SoftHyphen in line_atoms
            if let Some(sh_pos) = line_atoms
                .iter()
                .rposition(|a| matches!(a.kind, InlineAtomKind::SoftHyphen))
            {
                let has_space_after_sh = line_atoms[sh_pos + 1..].iter().any(|a| {
                    a.is_space() || matches!(a.kind, InlineAtomKind::WordBreakOpportunity)
                });
                if !has_space_after_sh {
                    let carryover: Vec<InlineAtom> = line_atoms.drain(sh_pos + 1..).collect();
                    for c in carryover.into_iter().rev() {
                        atom_queue.push_front(c);
                    }
                    line_atoms.pop(); // Remove SoftHyphen
                    if let Some(prev) = line_atoms.last_mut()
                        && let InlineAtomKind::Text { text, .. } = &mut prev.kind
                        && !text.ends_with('-')
                    {
                        *text = format!("{text}-").into();
                        let font_size = prev.style.font_size;
                        let weight = font_weight_for(&prev.style);
                        let family = font_family_for(&prev.style);
                        let letter_spacing_px =
                            prev.style
                                .letter_spacing()
                                .to_px(font_size, 16.0, layout_width);
                        prev.width = measure_text_width_with_style_and_spacing(
                            text,
                            font_size,
                            weight,
                            family,
                            letter_spacing_px,
                        );
                    }
                }
            }

            // Line break
            let block_start_x = if is_container_rtl { max_x } else { min_x };
            let line_h = sink.emit_line(
                &line_atoms,
                line_x,
                available_width,
                current_y,
                text_align,
                false,
                block_start_x,
                container.style.as_deref(),
            );
            current_y += line_h;
            is_first_line = false;
            line_atoms.clear();
            line_width = 0.0;
            line_count += 1;

            if let Some(max) = max_lines
                && line_count >= max
            {
                sink.apply_max_lines_ellipsis(layout_width);
                break;
            }

            if atom.is_space() && !is_pre {
                continue;
            }
        }

        line_width += atom.width;
        line_atoms.push(atom);
    }

    if !line_atoms.is_empty() && max_lines.is_none_or(|max| line_count < max) {
        let line_height = line_atoms.iter().map(|a| a.height).fold(0.0f32, f32::max);
        let (min_x, max_x) =
            float_ctx.available_span(current_y, line_height, container_x, layout_width);
        let (line_x, available_width, _) = get_line_x_and_width(min_x, max_x, is_first_line);
        let block_start_x = if is_container_rtl { max_x } else { min_x };

        let line_h = sink.emit_line(
            &line_atoms,
            line_x,
            available_width,
            current_y,
            text_align,
            true,
            block_start_x,
            container.style.as_deref(),
        );
        current_y += line_h;
    }

    Some((current_y - container_y, target_col_h, true))
}

pub(crate) use super::containing_block::resolve_inline_containing_blocks;
