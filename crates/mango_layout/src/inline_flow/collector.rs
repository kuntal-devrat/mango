use std::sync::Arc;

use mango_core::{EdgeSizes, Point, Rect};
use mango_css::computed::ComputedStyle;

use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::float::FloatContext;

use super::atom::{InlineAtom, InlineAtomKind};
use super::shaping::{font_family_for, font_weight_for, used_line_height};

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
        None,
        active_bidi_override,
    );
}

#[allow(clippy::too_many_arguments)]
fn collect_inline_atoms_internal(
    box_node: &LayoutBox,
    out: &mut Vec<InlineAtom>,
    link_target: Option<&str>,
    link_frame: Option<&str>,
    container_width: f32,
    container_height: f32,
    owner_inline_id: Option<mango_html::dom::NodeId>,
    positioned_inline_style: Option<&Arc<ComputedStyle>>,
    clip_text_style: Option<&Arc<ComputedStyle>>,
    active_bidi_override: Option<mango_css::values::UnicodeBidi>,
) {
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
    let next_clip_style = if box_node.is_out_of_flow() {
        None
    } else if box_node.box_type == BoxType::InlineNode
        && box_node.style.as_ref().is_some_and(|s| {
            s.is_visible()
                && (s.background_clip == mango_css::values::BackgroundClip::Text
                    || s.background_layers
                        .iter()
                        .any(|l| l.clip == mango_css::values::BackgroundClip::Text))
                && (s.background_color.a > 0
                    || s.background_image.is_some()
                    || s.background_gradient().is_some()
                    || s.background_layers
                        .iter()
                        .any(|l| l.gradient.is_some() || l.image.is_some()))
        })
    {
        box_node.style.as_ref()
    } else {
        clip_text_style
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
    if matches!(box_node.box_type, BoxType::TextNode(_))
        && let Some(clip_st) = next_clip_style
    {
        let mut merged = (*style).clone();
        merged.background_clip = clip_st.background_clip;
        merged.background_color = clip_st.background_color;
        merged.background_image = clip_st.background_image.clone();
        if !clip_st.background_layers.is_empty() {
            merged.background_layers = clip_st.background_layers.clone();
        }
        if let Some(grad) = clip_st.background_gradient() {
            merged.rare_box_mut().background_gradient = Some(grad.clone());
        }
        if clip_st.background_blend_mode() != mango_css::values::BlendMode::Normal {
            merged.rare_box_mut().background_blend_mode = clip_st.background_blend_mode();
        }
        if !clip_st.background_blend_modes().is_empty() {
            merged.rare_box_mut().background_blend_modes =
                clip_st.background_blend_modes().to_vec();
        }
        style = Arc::new(merged);
    }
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
            super::text_atoms::collect_text_atoms(
                raw_text.as_str(),
                &style,
                out,
                container_width,
                &current_link_smol,
                &current_frame_smol,
                next_owner_id,
            );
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
                    next_clip_style,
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
            } else if box_node.children.is_empty() && lead_spacing <= 0.0 && next_owner_id.is_some()
            {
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
