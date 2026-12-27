use crate::box_tree::LayoutBox;

/// CSS 2.1 Appendix E paint layers for ordering in-flow and positioned content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PaintLayer {
    /// Positioned children with negative z-index (CSS 2.1 App E layer 2)
    NegativeZ(i32),
    /// Block-level normal flow backgrounds (CSS 2.1 App E layer 3)
    BlockBackgrounds,
    /// Non-positioned floats (CSS 2.1 App E layer 4)
    Float,
    /// In-flow inline content (CSS 2.1 App E layer 5)
    Inline,
    /// Positioned children with z-index: auto or z-index: 0 (CSS 2.1 App E layer 6)
    ZeroOrAutoZ,
    /// Positioned children with positive z-index (CSS 2.1 App E layer 7)
    PositiveZ(i32),
    /// Top-layer elements (modal dialogs and open popovers) rendered above all normal z-index stacking contexts
    TopLayer(u32),
}

#[inline]
fn is_top_layer_element(box_node: &LayoutBox) -> bool {
    if box_node.attributes.is_empty() {
        return false;
    }
    let tag = box_node.tag_name.as_deref();
    let is_dialog = tag == Some("dialog");
    let is_select = tag == Some("select");
    for (k, v) in box_node.attributes.iter() {
        if k == "data-mango-popover-open" && v == "true" {
            return true;
        }
        if k == ":popover-open" && v == "true" {
            return true;
        }
        if is_dialog && k == "open" {
            return true;
        }
        if is_select && (k == "open" || ((k == "data-mango-open" || k == ":open") && v == "true")) {
            return true;
        }
    }
    false
}

#[inline]
fn creates_stacking_context_with_style(
    s: &mango_css::computed::ComputedStyle,
    is_flex_or_grid_item: bool,
) -> bool {
    ((s.position != mango_css::values::Position::Static || is_flex_or_grid_item)
        && s.z_index.is_some())
        || s.position == mango_css::values::Position::Fixed
        || s.opacity < 1.0
        || !s.transform().is_identity()
        || !s.filter().is_empty()
        || !s.backdrop_filter().is_empty()
        || s.isolation() == mango_css::values::Isolation::Isolate
        || s.mix_blend_mode() != mango_css::values::BlendMode::Normal
        || *s.clip_path() != mango_css::values::ClipPath::None
        || s.mask_image().is_some()
        || matches!(
            s.contain(),
            mango_css::values::Contain::Paint
                | mango_css::values::Contain::Strict
                | mango_css::values::Contain::Content
        )
        || s.container_type() != mango_css::values::ContainerType::Normal
        || s.will_change()
}

pub(crate) fn creates_stacking_context(box_node: &LayoutBox, is_flex_or_grid_item: bool) -> bool {
    if is_top_layer_element(box_node) {
        return true;
    }
    box_node
        .style
        .as_ref()
        .is_some_and(|s| creates_stacking_context_with_style(s, is_flex_or_grid_item))
}

pub(crate) fn paint_layer_of(box_node: &LayoutBox, is_flex_or_grid_item: bool) -> PaintLayer {
    if is_top_layer_element(box_node) {
        return PaintLayer::TopLayer(1);
    }
    if matches!(box_node.box_type, crate::BoxType::TextNode(_))
        && box_node.style.as_ref().map(|s| s.position) != Some(mango_css::values::Position::Sticky)
    {
        return PaintLayer::Inline;
    }
    if let Some(s) = &box_node.style {
        if creates_stacking_context_with_style(s, is_flex_or_grid_item) {
            match s.z_index {
                Some(z) if z < 0 => PaintLayer::NegativeZ(z),
                Some(z) if z > 0 => PaintLayer::PositiveZ(z),
                _ => PaintLayer::ZeroOrAutoZ,
            }
        } else if s.position != mango_css::values::Position::Static {
            PaintLayer::ZeroOrAutoZ
        } else if s.float != mango_css::values::Float::None {
            PaintLayer::Float
        } else if box_node.is_inline() || is_flex_or_grid_item {
            PaintLayer::Inline
        } else if has_positioned_descendant(box_node) {
            PaintLayer::ZeroOrAutoZ
        } else {
            PaintLayer::BlockBackgrounds
        }
    } else if box_node.is_inline() || is_flex_or_grid_item {
        PaintLayer::Inline
    } else if has_positioned_descendant(box_node) {
        PaintLayer::ZeroOrAutoZ
    } else {
        PaintLayer::BlockBackgrounds
    }
}

fn has_positioned_descendant(b: &LayoutBox) -> bool {
    // Memoized per box: assigning paint layers previously rescanned each
    // child's subtree, which is quadratic on deep documents.
    b.has_positioned_descendant()
}

use mango_paint::LayerPromotionReason;

/// Determines whether a layout box should be promoted to its own compositor layer.
pub fn promotion_reason_for_box(box_node: &LayoutBox) -> Option<LayerPromotionReason> {
    if let Some(tag) = box_node.tag_name.as_deref() {
        if tag.eq_ignore_ascii_case("video") {
            return Some(LayerPromotionReason::VideoElement);
        }
        if tag.eq_ignore_ascii_case("canvas") && box_node.get_attribute("data-webgl").is_some() {
            return Some(LayerPromotionReason::CanvasWebGL);
        }
    }
    if let Some(s) = &box_node.style {
        if s.position == mango_css::values::Position::Fixed {
            return Some(LayerPromotionReason::FixedPosition);
        }
        if s.will_change() {
            for prop in s.will_change_properties() {
                if let Some(reason) = LayerPromotionReason::from_will_change(prop) {
                    return Some(reason);
                }
            }
        }
        if !s.transform().is_identity() && s.transform().is_3d() {
            return Some(LayerPromotionReason::ThreeDTransform);
        }
    }
    None
}
