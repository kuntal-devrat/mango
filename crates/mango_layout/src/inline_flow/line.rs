use std::sync::Arc;

use mango_core::{EdgeSizes, Point, Rect};
use mango_css::computed::ComputedStyle;
use mango_css::values::{Display, TextAlign};

use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;

use super::atom::{InlineAtom, InlineAtomKind};
use super::metrics::measure_text_width_with_style;
use super::shaping::{
    font_family_for, font_weight_for, is_rtl_char, shape_and_bidi_text_with_dir,
    style_font_metrics, used_line_height,
};

/// Computes the distance from the top margin edge of an inline-block to the baseline
/// of its last in-flow line box, adhering to CSS 2.1 §10.8.1.
pub use super::baseline::find_inline_block_last_baseline_from_top;
pub(crate) use super::split::{split_overflow_text, try_auto_hyphenate};

const ATOM_L1_SIZE: usize = 2048;
const ATOM_L1_MASK: usize = ATOM_L1_SIZE - 1;

std::thread_local! {
    static MERGED_BUF_POOL: std::cell::RefCell<String> =
        std::cell::RefCell::new(String::with_capacity(512));
    static ATOM_L1: std::cell::RefCell<Vec<Option<mango_core::Atom>>> =
        std::cell::RefCell::new(vec![None; ATOM_L1_SIZE]);
}

#[inline]
fn acquire_merged_buf() -> String {
    MERGED_BUF_POOL.with(|cell| {
        cell.try_borrow_mut()
            .map(|mut s| {
                let mut taken = std::mem::take(&mut *s);
                taken.clear();
                taken
            })
            .unwrap_or_default()
    })
}

#[inline]
fn release_merged_buf(mut buf: String) {
    if buf.capacity() > 16 * 1024 {
        return;
    }
    buf.clear();
    MERGED_BUF_POOL.with(|cell| {
        if let Ok(mut s) = cell.try_borrow_mut()
            && buf.capacity() > s.capacity()
        {
            *s = buf;
        }
    });
}

#[inline]
fn intern_line_atom(s: &str) -> mango_core::Atom {
    if s.len() > 128 {
        return mango_core::Atom::from(s);
    }
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in s.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    let idx = (h as usize) & ATOM_L1_MASK;
    ATOM_L1.with(|cell| {
        let mut table = cell.borrow_mut();
        if let Some(existing) = &table[idx]
            && existing.as_ref() == s
        {
            return existing.clone();
        }
        let atom = mango_core::Atom::from(s);
        table[idx] = Some(atom.clone());
        atom
    })
}

struct LineVerticalMetrics<'a> {
    effective_atoms: smallvec::SmallVec<[&'a InlineAtom; 16]>,
    line_content_width: f32,
    baseline_from_line_top: f32,
    actual_line_height: f32,
    is_rtl: bool,
}

fn compute_line_vertical_metrics<'a>(
    line_atoms: &'a [InlineAtom],
    container_style: Option<&ComputedStyle>,
) -> LineVerticalMetrics<'a> {
    // Strip leading and trailing collapsible spaces from the line (CSS Text Level 3 § 4.1.1)
    let first_inflow_idx = line_atoms.iter().position(|a| {
        !matches!(
            a.kind,
            InlineAtomKind::OutOfFlow(_) | InlineAtomKind::Float(_)
        ) && (!a.is_space() || a.style.white_space == mango_css::values::WhiteSpace::BreakSpaces)
    });
    let last_inflow_idx = line_atoms.iter().rposition(|a| {
        !matches!(
            a.kind,
            InlineAtomKind::OutOfFlow(_) | InlineAtomKind::Float(_)
        ) && (!a.is_space() || a.style.white_space == mango_css::values::WhiteSpace::BreakSpaces)
    });

    let effective_atoms: smallvec::SmallVec<[&InlineAtom; 16]> = line_atoms
        .iter()
        .enumerate()
        .filter(|(idx, atom)| {
            if atom.is_space()
                && atom.style.white_space != mango_css::values::WhiteSpace::BreakSpaces
            {
                match (first_inflow_idx, last_inflow_idx) {
                    (Some(first), Some(last)) => {
                        if *idx < first {
                            return matches!(
                                atom.style.white_space,
                                mango_css::values::WhiteSpace::Pre
                                    | mango_css::values::WhiteSpace::PreWrap
                            );
                        }
                        if *idx > last {
                            return false;
                        }
                    }
                    _ => {
                        return matches!(
                            atom.style.white_space,
                            mango_css::values::WhiteSpace::Pre
                                | mango_css::values::WhiteSpace::PreWrap
                        );
                    }
                }
            }
            true
        })
        .map(|(_, atom)| atom)
        .collect();

    let fallback_atoms: smallvec::SmallVec<[&InlineAtom; 16]>;
    let atoms_for_metrics: &[&InlineAtom] = if effective_atoms.is_empty() {
        fallback_atoms = line_atoms.iter().collect();
        &fallback_atoms
    } else {
        &effective_atoms
    };

    let line_content_width: f32 = effective_atoms.iter().map(|a| a.width).sum();
    let min_line_height = atoms_for_metrics
        .iter()
        .map(|a| a.height)
        .fold(0.0f32, f32::max);

    // CSS 2.1 §10.8: Calculate unified baseline and total line box height across all inline boxes and text runs.
    // Each line box starts with a zero-width inline box with the containing element's font and line height
    // properties ("the strut"), which participates in baseline determination.
    // CSS 2.1 §9.2.1.1: An IB-split block occupies its own block line without an inline strut.
    let has_in_flow_content = line_atoms.iter().any(|a| match &a.kind {
        InlineAtomKind::Text { text, .. } => !text.is_empty(),
        InlineAtomKind::AtomicBox(b) => {
            b.dimensions.margin_box().width() > 0.0 || b.dimensions.margin_box().height() > 0.0
        }
        InlineAtomKind::LineBreak { .. } => true,
        InlineAtomKind::Spacing => a.width > 0.0,
        _ => false,
    });
    let is_ib_split_line = line_atoms.iter().any(|a| match &a.kind {
        InlineAtomKind::AtomicBox(b) => matches!(b.box_type, crate::BoxType::BlockNode),
        _ => false,
    });
    let strut_style = if is_ib_split_line || !has_in_flow_content {
        None
    } else {
        container_style.or_else(|| atoms_for_metrics.first().map(|a| a.style.as_ref()))
    };
    let (mut max_above, mut max_below) = if let Some(s) = strut_style {
        let m = style_font_metrics(s);
        let natural_h = m.ascent + m.descent;
        let half_leading = (m.line_height - natural_h) / 2.0;
        (half_leading + m.ascent, half_leading + m.descent)
    } else {
        (0.0, 0.0)
    };

    let mut last_style_metrics: Option<(
        usize,
        mango_paint::FontFamily,
        mango_paint::FontWeight,
        f32,
        f32,
        f32,
    )> = None;
    for atom in atoms_for_metrics {
        match &atom.kind {
            InlineAtomKind::Text { .. } => {
                let style_ptr = Arc::as_ptr(&atom.style) as usize;
                let (family, weight, ascent, descent, lh) = match last_style_metrics {
                    Some((ptr, fam, wt, asc, desc, lh)) if ptr == style_ptr => {
                        (fam, wt, asc, desc, lh)
                    }
                    _ => {
                        let m = style_font_metrics(&atom.style);
                        last_style_metrics = Some((
                            style_ptr,
                            m.family,
                            m.weight,
                            m.ascent,
                            m.descent,
                            m.line_height,
                        ));
                        (m.family, m.weight, m.ascent, m.descent, m.line_height)
                    }
                };
                let _ = (family, weight);
                let natural_h = ascent + descent;
                let half_leading = (lh - natural_h) / 2.0;
                let above = half_leading + ascent;
                let below = half_leading + descent;
                match atom.style.vertical_align {
                    mango_css::values::VerticalAlign::Baseline => {
                        max_above = max_above.max(above);
                        max_below = max_below.max(below);
                    }
                    mango_css::values::VerticalAlign::Middle => {
                        let x_mid = atom.style.font_size * 0.25;
                        max_above = max_above.max(above * 0.5 + x_mid);
                        max_below = max_below.max((below * 0.5 - x_mid).max(0.0));
                    }
                    mango_css::values::VerticalAlign::Super => {
                        max_above = max_above.max(above + ascent * 0.35);
                        max_below = max_below.max(below);
                    }
                    mango_css::values::VerticalAlign::Sub => {
                        max_above = max_above.max(above);
                        max_below = max_below.max(below + descent * 0.5);
                    }
                    mango_css::values::VerticalAlign::Top
                    | mango_css::values::VerticalAlign::TextTop
                    | mango_css::values::VerticalAlign::Bottom
                    | mango_css::values::VerticalAlign::TextBottom => {
                        // Elements aligned to top/bottom do not participate in baseline determination.
                    }
                }
            }
            InlineAtomKind::AtomicBox(atomic_box) => {
                if atomic_box.tag_name.as_deref() == Some("ruby") {
                    let rt_h = atomic_box
                        .children
                        .first()
                        .map(|c| c.dimensions.content.height())
                        .unwrap_or(0.0);
                    let base_h = atomic_box
                        .children
                        .get(1)
                        .map(|c| c.dimensions.content.height())
                        .unwrap_or(atom.height - rt_h);
                    let base_ascent = base_h * 0.8;
                    let base_descent = base_h * 0.2;
                    max_above = max_above.max(rt_h + base_ascent);
                    max_below = max_below.max(base_descent);
                } else {
                    match atom.style.vertical_align {
                        mango_css::values::VerticalAlign::Baseline => {
                            if let Some(baseline_dist) =
                                find_inline_block_last_baseline_from_top(atomic_box)
                            {
                                max_above = max_above.max(baseline_dist);
                                max_below = max_below.max((atom.height - baseline_dist).max(0.0));
                            } else {
                                max_above = max_above.max(atom.height);
                            }
                        }
                        mango_css::values::VerticalAlign::Middle => {
                            let x_mid = atom.style.font_size * 0.25;
                            max_above = max_above.max(atom.height * 0.5 + x_mid);
                            max_below = max_below.max((atom.height * 0.5 - x_mid).max(0.0));
                        }
                        mango_css::values::VerticalAlign::Super => {
                            max_above = max_above.max(atom.height + 4.0);
                        }
                        mango_css::values::VerticalAlign::Sub => {
                            max_above = max_above.max((atom.height - 4.0).max(0.0));
                        }
                        mango_css::values::VerticalAlign::Top
                        | mango_css::values::VerticalAlign::TextTop
                        | mango_css::values::VerticalAlign::Bottom
                        | mango_css::values::VerticalAlign::TextBottom => {
                            // Elements aligned to top/bottom do not participate in baseline determination.
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if max_above + max_below <= 0.0 {
        max_above = min_line_height * 0.8;
        max_below = min_line_height * 0.2;
    }
    let baseline_from_line_top = max_above;
    let mut actual_line_height = if !has_in_flow_content
        || line_atoms.iter().all(|a| {
            matches!(
                a.kind,
                InlineAtomKind::OutOfFlow(_) | InlineAtomKind::Float(_)
            )
        }) {
        0.0
    } else {
        (max_above + max_below).max(min_line_height).max(1.0)
    };

    for atom in atoms_for_metrics {
        if matches!(
            atom.style.vertical_align,
            mango_css::values::VerticalAlign::Top
                | mango_css::values::VerticalAlign::TextTop
                | mango_css::values::VerticalAlign::Bottom
                | mango_css::values::VerticalAlign::TextBottom
        ) {
            actual_line_height = actual_line_height.max(atom.height);
        }
    }

    let is_rtl = atoms_for_metrics
        .first()
        .map(|a| a.style.direction == mango_css::values::Direction::Rtl)
        .unwrap_or(false);

    LineVerticalMetrics {
        effective_atoms,
        line_content_width,
        baseline_from_line_top,
        actual_line_height,
        is_rtl,
    }
}

/// Computes the used vertical height of a laid-out line without allocating
/// merged text runs or placed `LayoutBox` nodes.
pub(crate) fn measure_line_height(
    line_atoms: &[InlineAtom],
    container_style: Option<&ComputedStyle>,
) -> f32 {
    if line_atoms.is_empty() {
        return 16.0;
    }
    compute_line_vertical_metrics(line_atoms, container_style).actual_line_height
}

pub(crate) fn finalize_line(
    line_atoms: &[InlineAtom],
    start_x: f32,
    available_width: f32,
    line_y: f32,
    text_align: TextAlign,
    out: &mut Vec<LayoutBox>,
    is_last_line: bool,
    block_start_x: f32,
    container_style: Option<&ComputedStyle>,
) -> f32 {
    if line_atoms.is_empty() {
        return 16.0;
    }

    let LineVerticalMetrics {
        effective_atoms,
        line_content_width,
        baseline_from_line_top,
        actual_line_height,
        is_rtl,
    } = compute_line_vertical_metrics(line_atoms, container_style);

    let mut space_expansion = 0.0f32;
    if text_align == TextAlign::Justify && !is_last_line {
        let free_space = (available_width - line_content_width).max(0.0);
        let space_count = effective_atoms.iter().filter(|a| a.is_space()).count();
        if space_count > 0 && free_space > 0.0 {
            space_expansion = free_space / space_count as f32;
        }
    }

    let offset_x = match text_align {
        TextAlign::Start | TextAlign::Left => {
            if text_align == TextAlign::Start && is_rtl {
                (available_width - line_content_width).max(0.0)
            } else {
                0.0
            }
        }
        TextAlign::End | TextAlign::Right => {
            if text_align == TextAlign::End && !is_rtl {
                (available_width - line_content_width).max(0.0)
            } else if text_align == TextAlign::End && is_rtl {
                0.0
            } else {
                (available_width - line_content_width).max(0.0)
            }
        }
        TextAlign::Center => ((available_width - line_content_width) / 2.0).max(0.0),
        TextAlign::Justify => {
            if is_last_line && is_rtl {
                (available_width - line_content_width).max(0.0)
            } else {
                0.0
            }
        }
    };

    // Merge contiguous text atoms on this line that share identical style and link target.
    struct MergedRun {
        first: smol_str::SmolStr,
        extra_start: usize,
        extra_len: usize,
        style: Arc<ComputedStyle>,
        start_x: f32,
        width: f32,
        link_target: Option<smol_str::SmolStr>,
        link_frame: Option<smol_str::SmolStr>,
        owner_inline_id: Option<mango_html::dom::NodeId>,
        /// Font ascent, in pixels, at this run's font size.
        ascent: f32,
        /// Font descent (positive), in pixels, at this run's font size.
        descent: f32,
    }

    let mut merged_buf = acquire_merged_buf();
    let mut runs: smallvec::SmallVec<[MergedRun; 4]> = smallvec::SmallVec::new();
    let mut cursor_x = if is_rtl {
        start_x + offset_x + line_content_width
    } else {
        start_x + offset_x
    };

    let flush_text_runs = |runs: &mut smallvec::SmallVec<[MergedRun; 4]>,
                           buf: &mut String,
                           out: &mut Vec<LayoutBox>| {
        for run in runs.drain(..) {
            let is_rtl_dir = run.style.direction == mango_css::values::Direction::Rtl;
            let is_override = matches!(
                run.style.unicode_bidi,
                mango_css::values::UnicodeBidi::BidiOverride
                    | mango_css::values::UnicodeBidi::IsolateOverride
            );
            let s = if run.extra_len == 0 {
                run.first.as_str()
            } else {
                &buf[run.extra_start..run.extra_start + run.extra_len]
            };
            let text_atom: mango_core::Atom = if is_override && is_rtl_dir {
                s.chars().rev().collect::<String>().into()
            } else if !s.is_ascii() && s.chars().any(is_rtl_char) {
                shape_and_bidi_text_with_dir(s, is_rtl_dir).into()
            } else {
                intern_line_atom(s)
            };
            let ascent = run.ascent;
            let descent = run.descent;
            let natural_h = ascent + descent;
            // Top of this run's inline box: the line baseline minus its own ascent.
            let text_top = line_y + baseline_from_line_top - ascent;

            let run_y = match run.style.vertical_align {
                mango_css::values::VerticalAlign::Baseline => text_top,
                mango_css::values::VerticalAlign::Middle => {
                    line_y + baseline_from_line_top - (ascent * 0.5) - (natural_h * 0.5)
                }
                mango_css::values::VerticalAlign::Super => text_top - (ascent * 0.35),
                mango_css::values::VerticalAlign::Sub => text_top + (descent * 0.5),
                mango_css::values::VerticalAlign::Top
                | mango_css::values::VerticalAlign::TextTop => {
                    let family = font_family_for(&run.style);
                    let weight = font_weight_for(&run.style);
                    let lh = used_line_height(&run.style, family, weight);
                    line_y + (lh - natural_h) / 2.0
                }
                mango_css::values::VerticalAlign::Bottom
                | mango_css::values::VerticalAlign::TextBottom => {
                    let family = font_family_for(&run.style);
                    let weight = font_weight_for(&run.style);
                    let lh = used_line_height(&run.style, family, weight);
                    let half_leading = (lh - natural_h) / 2.0;
                    line_y + (actual_line_height - lh).max(0.0) + half_leading
                }
            };

            let mut box_node = LayoutBox::new(BoxType::TextNode(text_atom), Some(run.style));
            let sticky_margin_top = if run.owner_inline_id.is_some()
                && box_node.style.as_ref().map(|s| s.position)
                    == Some(mango_css::values::Position::Sticky)
            {
                (run_y - line_y).max(0.0)
            } else {
                0.0
            };
            box_node.dimensions = Dimensions {
                content: Rect::new(run.start_x, run_y, run.width, natural_h),
                padding: EdgeSizes::ZERO,
                border: EdgeSizes::ZERO,
                margin: EdgeSizes {
                    top: sticky_margin_top,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                },
                ..Default::default()
            };
            box_node.link_target = run.link_target.map(|s| s.to_string());
            box_node.link_frame = run.link_frame.map(|s| s.to_string());
            box_node.node_id = run.owner_inline_id;

            // Relative positioning offset (CSS 2.1 §9.4.3)
            if box_node.style.as_ref().map(|s| s.position)
                == Some(mango_css::values::Position::Relative)
            {
                let cb_dims = crate::dimensions::Dimensions::new(mango_core::Rect::new(
                    0.0,
                    0.0,
                    available_width,
                    0.0,
                ));
                crate::block_flow::positioned::apply_relative_offset(&mut box_node, &cb_dims);
            }

            out.push(box_node);
        }
        buf.clear();
    };

    let atom_dirs = super::line_bidi::resolve_line_atom_dirs(&effective_atoms, is_rtl);

    let mut seg_start = 0;
    while seg_start < effective_atoms.len() {
        let (seg_rtl, seg_end, seg_w) = match &atom_dirs {
            None => (
                false,
                effective_atoms.len(),
                line_content_width
                    + if space_expansion > 0.0 {
                        effective_atoms.iter().filter(|a| a.is_space()).count() as f32
                            * space_expansion
                    } else {
                        0.0
                    },
            ),
            Some(dirs) => {
                let seg_rtl = dirs[seg_start];
                let mut seg_end = seg_start;
                let mut seg_w = 0.0f32;
                while seg_end < effective_atoms.len() && dirs[seg_end] == seg_rtl {
                    let w = if effective_atoms[seg_end].is_space() {
                        effective_atoms[seg_end].width + space_expansion
                    } else {
                        effective_atoms[seg_end].width
                    };
                    seg_w += w;
                    seg_end += 1;
                }
                (seg_rtl, seg_end, seg_w)
            }
        };

        let mut seg_cursor_x = if is_rtl {
            if seg_rtl { cursor_x } else { cursor_x - seg_w }
        } else {
            if seg_rtl { cursor_x + seg_w } else { cursor_x }
        };

        for atom in &effective_atoms[seg_start..seg_end] {
            let atom_w = if atom.is_space() {
                atom.width + space_expansion
            } else {
                atom.width
            };

            let atom_start_x = if is_rtl {
                if seg_rtl {
                    seg_cursor_x -= atom_w;
                    seg_cursor_x
                } else {
                    let sx = seg_cursor_x;
                    seg_cursor_x += atom_w;
                    sx
                }
            } else {
                if seg_rtl {
                    seg_cursor_x -= atom_w;
                    seg_cursor_x
                } else {
                    let sx = seg_cursor_x;
                    seg_cursor_x += atom_w;
                    sx
                }
            };

            match &atom.kind {
                InlineAtomKind::Text { text, .. } => {
                    let can_merge = if let Some(last_run) = runs.last_mut() {
                        last_run.owner_inline_id == atom.owner_inline_id
                            && last_run.link_target == atom.link_target
                            && last_run.link_frame == atom.link_frame
                            && last_run.style.color == atom.style.color
                            && last_run.style.font_size == atom.style.font_size
                            && last_run.style.font_weight == atom.style.font_weight
                            && last_run.style.font_family == atom.style.font_family
                            && last_run.style.font_style == atom.style.font_style
                            && last_run.style.text_decoration == atom.style.text_decoration
                            && last_run.style.letter_spacing() == atom.style.letter_spacing()
                            && last_run.style.vertical_align == atom.style.vertical_align
                            && last_run.style.direction == atom.style.direction
                            && last_run.style.unicode_bidi == atom.style.unicode_bidi
                            && last_run.style.visibility == atom.style.visibility
                            && (last_run.style.opacity - atom.style.opacity).abs() < 0.001
                            && (last_run.style.word_spacing() == mango_css::values::Length::Px(0.0)
                                && atom.style.word_spacing() == mango_css::values::Length::Px(0.0))
                    } else {
                        false
                    };

                    if can_merge {
                        if let Some(last_run) = runs.last_mut() {
                            if last_run.extra_len == 0 {
                                last_run.extra_start = merged_buf.len();
                                merged_buf.push_str(&last_run.first);
                                last_run.extra_len = last_run.first.len();
                            }
                            debug_assert_eq!(
                                last_run.extra_start + last_run.extra_len,
                                merged_buf.len()
                            );
                            merged_buf.push_str(text);
                            last_run.extra_len += text.len();
                            if is_rtl && seg_rtl {
                                last_run.start_x = atom_start_x;
                            }
                            last_run.width += atom_w;
                        }
                    } else {
                        let m = style_font_metrics(&atom.style);
                        runs.push(MergedRun {
                            first: text.clone(),
                            extra_start: 0,
                            extra_len: 0,
                            start_x: atom_start_x,
                            width: atom_w,
                            link_target: atom.link_target.clone(),
                            link_frame: atom.link_frame.clone(),
                            ascent: m.ascent,
                            descent: m.descent,
                            style: atom.style.clone(),
                            owner_inline_id: atom.owner_inline_id,
                        });
                    }
                }
                InlineAtomKind::AtomicBox(atomic_box) => {
                    flush_text_runs(&mut runs, &mut merged_buf, out);

                    let mut placed = (**atomic_box).clone();
                    let box_outer_x = atom_start_x;
                    let box_outer_y = if atomic_box.tag_name.as_deref() == Some("ruby") {
                        let rt_h = atomic_box
                            .children
                            .first()
                            .map(|c| c.dimensions.content.height())
                            .unwrap_or(0.0);
                        let base_h = atomic_box
                            .children
                            .get(1)
                            .map(|c| c.dimensions.content.height())
                            .unwrap_or(atom.height - rt_h);
                        let base_ascent = base_h * 0.8;
                        line_y + baseline_from_line_top - (rt_h + base_ascent)
                    } else {
                        match atom.style.vertical_align {
                            mango_css::values::VerticalAlign::Baseline => {
                                if let Some(baseline_dist) =
                                    find_inline_block_last_baseline_from_top(atomic_box)
                                {
                                    line_y + baseline_from_line_top - baseline_dist
                                } else {
                                    line_y + baseline_from_line_top - atom.height
                                }
                            }
                            mango_css::values::VerticalAlign::Top => line_y,
                            mango_css::values::VerticalAlign::Bottom => {
                                line_y + (actual_line_height - atom.height).max(0.0)
                            }
                            mango_css::values::VerticalAlign::Middle => {
                                let x_mid = atom.style.font_size * 0.25;
                                line_y + baseline_from_line_top - x_mid - (atom.height * 0.5)
                            }
                            mango_css::values::VerticalAlign::Super => {
                                line_y + baseline_from_line_top - atom.height - 4.0
                            }
                            mango_css::values::VerticalAlign::Sub => {
                                line_y + baseline_from_line_top - atom.height + 4.0
                            }
                            mango_css::values::VerticalAlign::TextTop => line_y,
                            mango_css::values::VerticalAlign::TextBottom => {
                                line_y + (actual_line_height - atom.height).max(0.0)
                            }
                        }
                    };

                    let new_content_x = box_outer_x
                        + placed.dimensions.margin.left
                        + placed.dimensions.border.left
                        + placed.dimensions.padding.left;
                    let new_content_y = box_outer_y
                        + placed.dimensions.margin.top
                        + placed.dimensions.border.top
                        + placed.dimensions.padding.top;

                    let dx = new_content_x - placed.dimensions.content.x();
                    let dy = new_content_y - placed.dimensions.content.y();
                    placed.dimensions.content.origin = Point::new(new_content_x, new_content_y);
                    crate::block_flow::shift_descendants(&mut placed, dx, dy);

                    if placed.link_target.is_none() && atom.link_target.is_some() {
                        placed.link_target = atom.link_target.as_ref().map(|s| s.to_string());
                    }
                    if placed.link_frame.is_none() && atom.link_frame.is_some() {
                        placed.link_frame = atom.link_frame.as_ref().map(|s| s.to_string());
                    }
                    if placed.node_id.is_none() && atom.owner_inline_id.is_some() {
                        placed.node_id = atom.owner_inline_id;
                    }

                    // Relative positioning offset (CSS 2.1 §9.4.3)
                    if placed.style.as_ref().map(|s| s.position)
                        == Some(mango_css::values::Position::Relative)
                    {
                        let cb_dims = crate::dimensions::Dimensions::new(mango_core::Rect::new(
                            0.0,
                            0.0,
                            available_width,
                            0.0,
                        ));
                        crate::block_flow::positioned::apply_relative_offset(&mut placed, &cb_dims);
                    }

                    out.push(placed);
                }
                InlineAtomKind::Spacing => {
                    flush_text_runs(&mut runs, &mut merged_buf, out);
                }
                InlineAtomKind::LineBreak { .. } => {
                    flush_text_runs(&mut runs, &mut merged_buf, out);
                }
                InlineAtomKind::Float(_) => {
                    flush_text_runs(&mut runs, &mut merged_buf, out);
                }
                InlineAtomKind::OutOfFlow(oof) => {
                    flush_text_runs(&mut runs, &mut merged_buf, out);
                    let mut placed = (**oof).clone();
                    let is_block_level = placed
                        .style
                        .as_ref()
                        .map(|s| {
                            matches!(
                                s.original_display,
                                Display::Block
                                    | Display::Flex
                                    | Display::Grid
                                    | Display::Table
                                    | Display::InlineTable
                                    | Display::ListItem
                                    | Display::FlowRoot
                            )
                        })
                        .unwrap_or(false);
                    let hyp_w =
                        crate::block_flow::calculate_shrink_to_fit_width(&placed, available_width);
                    let had_in_flow_before = !runs.is_empty()
                        || out.iter().any(|b| {
                            !matches!(
                                b.style.as_ref().map(|s| s.position),
                                Some(
                                    mango_css::values::Position::Absolute
                                        | mango_css::values::Position::Fixed
                                )
                            )
                        });
                    let (oof_x, oof_y) = if is_block_level {
                        let bx = if is_rtl {
                            block_start_x - hyp_w
                        } else {
                            block_start_x
                        };
                        let by = if had_in_flow_before {
                            line_y + actual_line_height
                        } else {
                            line_y
                        };
                        (bx, by)
                    } else if seg_rtl {
                        (atom_start_x - hyp_w, line_y)
                    } else {
                        (atom_start_x, line_y)
                    };
                    placed.dimensions.content.origin = Point::new(oof_x, oof_y);
                    placed.static_position = Some(Point::new(oof_x, oof_y));
                    placed.containing_inline_id = atom.owner_inline_id;
                    out.push(placed);
                }
                InlineAtomKind::WordBreakOpportunity | InlineAtomKind::SoftHyphen => {}
            }
        }

        if is_rtl {
            cursor_x -= seg_w;
        } else {
            cursor_x += seg_w;
        }
        seg_start = seg_end;
    }

    // Handle text-overflow: ellipsis
    let has_ellipsis = effective_atoms
        .iter()
        .any(|a| a.style.text_overflow == mango_css::values::TextOverflow::Ellipsis);
    if has_ellipsis && available_width > 0.0 {
        let max_x = start_x + available_width;
        if let Some(overflow_idx) = runs.iter().position(|r| r.start_x + r.width > max_x) {
            let mut target_idx = overflow_idx;
            loop {
                let r = &runs[target_idx];
                let font_size = r.style.font_size;
                let weight = font_weight_for(&r.style);
                let family = font_family_for(&r.style);
                let ell_w = measure_text_width_with_style("…", font_size, weight, family);
                let avail_for_text = max_x - r.start_x - ell_w;

                if avail_for_text > 0.0 || target_idx == 0 {
                    let run = &mut runs[target_idx];
                    let orig_str = if run.extra_len == 0 {
                        run.first.as_str()
                    } else {
                        &merged_buf[run.extra_start..run.extra_start + run.extra_len]
                    };
                    let mut s = String::with_capacity(orig_str.len() + 3);
                    s.push_str(orig_str);
                    while !s.is_empty() {
                        let w = measure_text_width_with_style(&s, font_size, weight, family);
                        if w <= avail_for_text.max(0.0) {
                            break;
                        }
                        s.pop();
                    }
                    s.push('…');
                    run.width = measure_text_width_with_style(&s, font_size, weight, family);
                    run.extra_start = merged_buf.len();
                    run.extra_len = s.len();
                    merged_buf.push_str(&s);
                    runs.truncate(target_idx + 1);
                    break;
                } else if target_idx > 0 {
                    target_idx -= 1;
                } else {
                    break;
                }
            }
        }
    }

    flush_text_runs(&mut runs, &mut merged_buf, out);
    release_merged_buf(merged_buf);
    actual_line_height
}
