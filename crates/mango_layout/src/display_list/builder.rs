use mango_core::Rect;
use mango_paint::{DisplayCommand, DisplayList};

use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;

use std::sync::Arc;

use super::background::paint_background;
use super::borders::paint_borders;
use super::forms::render_form_control;
use super::media::paint_media;
use super::stacking::{
    StickyContainingBlock, StickyScrollViewports, paint_children_and_scrollbars,
};
use super::text::{ClipTextPaint, extract_clip_text_paint, paint_text};
use super::types::{mul_matrix, resolve_origin};

/// Generates a [`DisplayList`] from a laid-out box tree.
pub fn build_display_list(root: &LayoutBox) -> DisplayList {
    build_display_list_with_scroll(root, 0.0)
}

/// Generates a [`DisplayList`] with a given vertical scroll offset,
/// properly offsetting `position: sticky` and `position: fixed` elements.
pub fn build_display_list_with_scroll(root: &LayoutBox, scroll_y: f32) -> DisplayList {
    build_display_list_with_scroll_xy(root, 0.0, scroll_y)
}

/// Generates a [`DisplayList`] with horizontal and vertical scroll offsets,
/// properly offsetting `position: sticky` and `position: fixed` elements.
pub fn build_display_list_with_scroll_xy(
    root: &LayoutBox,
    scroll_x: f32,
    scroll_y: f32,
) -> DisplayList {
    let mut list = DisplayList::with_capacity(64);
    build_display_list_with_scroll_into(root, scroll_x, scroll_y, &mut list);
    list
}

/// Populates an existing [`DisplayList`] (clearing it first while retaining its backing capacity).
pub fn build_display_list_with_scroll_into(
    root: &LayoutBox,
    scroll_x: f32,
    scroll_y: f32,
    list: &mut DisplayList,
) {
    list.clear();

    // CSS 2.1 §14.2 & CSS Backgrounds 3 §2.11: The Canvas Background
    // The background of the root element (<html>) becomes the background of the canvas.
    // If the root element has a transparent background, the background of the <body>
    // element propagates to the canvas instead, and the body's own background becomes transparent.
    let html_box = if root
        .tag_name
        .as_deref()
        .is_some_and(|t| t.eq_ignore_ascii_case("html"))
    {
        Some(root)
    } else {
        root.children.iter().find(|c| {
            c.tag_name
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("html"))
        })
    };

    let body_box = if let Some(h) = html_box {
        h.children.iter().find(|c| {
            c.tag_name
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("body"))
        })
    } else if root
        .tag_name
        .as_deref()
        .is_some_and(|t| t.eq_ignore_ascii_case("body"))
    {
        Some(root)
    } else {
        None
    };

    let has_visible_bg = |b: &LayoutBox| -> bool {
        if let Some(s) = &b.style {
            (s.background_color != mango_core::Color::TRANSPARENT && s.background_color.a > 0)
                || !s.background_layers.is_empty()
        } else {
            false
        }
    };

    let mut skip_html_bg = false;
    let mut skip_body_bg = false;

    let uses_border_area = |b: &LayoutBox| -> bool {
        b.style.as_ref().is_some_and(|s| {
            matches!(
                s.background_clip,
                mango_css::values::BackgroundClip::BorderArea
                    | mango_css::values::BackgroundClip::BorderAreaText
            ) || (!s.background_layers.is_empty()
                && s.background_layers.iter().all(|l| {
                    matches!(
                        l.clip,
                        mango_css::values::BackgroundClip::BorderArea
                            | mango_css::values::BackgroundClip::BorderAreaText
                    )
                }))
        })
    };

    if let Some(h) = html_box.filter(|h| has_visible_bg(h)) {
        if uses_border_area(h) {
            paint_background(
                h,
                h.style.as_deref(),
                h.dimensions.border_box(),
                h.dimensions.padding_box(),
                h.dimensions.content,
                1.0,
                scroll_x,
                scroll_y,
                false,
                &mut *list,
            );
        } else {
            let (vw, vh) = mango_css::get_current_viewport();
            let canvas_w = vw.max(root.dimensions.border_box().width()).max(10_000.0);
            let canvas_h = vh.max(root.dimensions.border_box().height()).max(10_000.0);
            let canvas_rect = Rect::new(0.0, 0.0, canvas_w, canvas_h);
            paint_background(
                h,
                h.style.as_deref(),
                canvas_rect,
                canvas_rect,
                canvas_rect,
                1.0,
                scroll_x,
                scroll_y,
                true,
                list,
            );
        }
        skip_html_bg = true;
    } else if let Some(b) = body_box.filter(|b| has_visible_bg(b)) {
        if uses_border_area(b) {
            if let Some(h) = html_box {
                paint_background(
                    h,
                    b.style.as_deref(),
                    h.dimensions.border_box(),
                    h.dimensions.padding_box(),
                    h.dimensions.content,
                    1.0,
                    scroll_x,
                    scroll_y,
                    false,
                    list,
                );
            }
        } else {
            let (vw, vh) = mango_css::get_current_viewport();
            let canvas_w = vw.max(root.dimensions.border_box().width()).max(10_000.0);
            let canvas_h = vh.max(root.dimensions.border_box().height()).max(10_000.0);
            let canvas_rect = Rect::new(0.0, 0.0, canvas_w, canvas_h);
            paint_background(
                b,
                b.style.as_deref(),
                canvas_rect,
                canvas_rect,
                canvas_rect,
                1.0,
                scroll_x,
                scroll_y,
                true,
                list,
            );
        }
        skip_body_bg = true;
    }

    let mut init_offset_x = 0.0;
    let mut init_offset_y = 0.0;
    if let Some(s) = &root.style
        && s.position == mango_css::values::Position::Fixed
    {
        init_offset_x = scroll_x;
        init_offset_y = scroll_y;
    }
    let (viewport_width, viewport_height) = mango_css::get_current_viewport();
    let viewport = Rect::new(scroll_x, scroll_y, viewport_width, viewport_height);
    render_layout_box(
        root,
        list,
        1.0,
        init_offset_x,
        init_offset_y,
        scroll_x,
        scroll_y,
        StickyScrollViewports {
            x: Some(viewport),
            y: Some(viewport),
        },
        None,
        0.0,
        0.0,
        None,
        skip_html_bg,
        skip_body_bg,
        true,
        None,
    );
}

/// Wraps [`render_layout_box_inner`] to apply CSS visual effects (`mix-blend-mode`, `transform`,
/// `clip-path`, `filter`, and `backdrop-filter`) to the element's whole painted subtree.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_layout_box(
    box_node: &LayoutBox,
    list: &mut DisplayList,
    parent_opacity: f32,
    offset_x: f32,
    offset_y: f32,
    scroll_x: f32,
    scroll_y: f32,
    scroll_viewport: StickyScrollViewports,
    table_rect: Option<Rect>,
    escaped_scroll_x: f32,
    escaped_scroll_y: f32,
    sticky_cb: Option<StickyContainingBlock>,
    skip_html_bg: bool,
    skip_body_bg: bool,
    is_stacking_context: bool,
    parent_clip_text: Option<&Arc<ClipTextPaint>>,
) {
    let s_ref = box_node.style.as_ref();

    let push_blend =
        s_ref.is_some_and(|st| st.mix_blend_mode() != mango_css::values::BlendMode::Normal);
    if let Some(st) = s_ref {
        if push_blend {
            list.push(DisplayCommand::PushBlendMode {
                mode: st.mix_blend_mode(),
            });
        }
    }

    // A CSS transform establishes a containing block for fixed/absolute descendants
    // and offsets the element and everything inside it.
    let transform_matrix = s_ref.and_then(|s| {
        if s.transform().is_identity() {
            None
        } else {
            let border_box = box_node.dimensions.border_box();
            let origin_x = border_box.x()
                + offset_x
                + resolve_origin(s.transform_origin_x(), border_box.width());
            let origin_y = border_box.y()
                + offset_y
                + resolve_origin(s.transform_origin_y(), border_box.height());
            // translate(origin) * transform * translate(-origin)
            let to_origin = [1.0, 0.0, 0.0, 1.0, origin_x, origin_y];
            let from_origin = [1.0, 0.0, 0.0, 1.0, -origin_x, -origin_y];
            Some(mul_matrix(
                mul_matrix(
                    to_origin,
                    s.transform()
                        .to_matrix_with_size(border_box.width(), border_box.height()),
                ),
                from_origin,
            ))
        }
    });

    if let Some(matrix) = transform_matrix {
        list.push(DisplayCommand::PushTransform { matrix });
    }

    let border_box = box_node.dimensions.border_box();
    let elem_rect = Rect::new(
        border_box.x() + offset_x,
        border_box.y() + offset_y,
        border_box.width(),
        border_box.height(),
    );

    let push_clip_path =
        s_ref.is_some_and(|st| *st.clip_path() != mango_css::values::ClipPath::None);
    let clip_path_uses_shape_mask = s_ref.is_some_and(|st| {
        st.clip_path_box() != mango_css::values::GeometryBox::BorderBox
            && !matches!(
                st.clip_path(),
                mango_css::values::ClipPath::None | mango_css::values::ClipPath::Url(_)
            )
    });
    let push_filter = s_ref.is_some_and(|st| !st.filter().is_empty());
    let push_backdrop = s_ref.is_some_and(|st| !st.backdrop_filter().is_empty());

    let mut pushed_clip_cmd = false;
    if let Some(st) = s_ref {
        if st.clip() != mango_css::values::ClipRect::Auto
            && matches!(
                st.position,
                mango_css::values::Position::Absolute | mango_css::values::Position::Fixed
            )
        {
            if let mango_css::values::ClipRect::Rect {
                top,
                right,
                bottom,
                left,
            } = st.clip()
            {
                let fs = st.font_size;
                let rfs = st.root_font_size;
                let bw = elem_rect.width();
                let bh = elem_rect.height();
                let top_px = match top {
                    mango_css::values::Length::Auto => 0.0,
                    l => l.to_px_with_viewport(fs, rfs, bh, bh),
                };
                let left_px = match left {
                    mango_css::values::Length::Auto => 0.0,
                    l => l.to_px_with_viewport(fs, rfs, bw, bw),
                };
                let bottom_px = match bottom {
                    mango_css::values::Length::Auto => bh,
                    l => l.to_px_with_viewport(fs, rfs, bh, bh),
                };
                let right_px = match right {
                    mango_css::values::Length::Auto => bw,
                    l => l.to_px_with_viewport(fs, rfs, bw, bw),
                };
                let w = (right_px - left_px).max(0.0);
                let h = (bottom_px - top_px).max(0.0);
                let clip_r = Rect::new(elem_rect.x() + left_px, elem_rect.y() + top_px, w, h);
                list.push(DisplayCommand::PushClip { rect: clip_r });
                pushed_clip_cmd = true;
                if w <= 0.001 || h <= 0.001 {
                    list.push(DisplayCommand::PopClip);
                    if transform_matrix.is_some() {
                        list.push(DisplayCommand::PopTransform);
                    }
                    if push_blend {
                        list.push(DisplayCommand::PopBlendMode);
                    }
                    return;
                }
            }
        }

        if push_clip_path {
            let pb = box_node.dimensions.padding_box();
            let cb = box_node.dimensions.content;
            let shift_r =
                |r: Rect| Rect::new(r.x() + offset_x, r.y() + offset_y, r.width(), r.height());
            let pad_r = shift_r(pb);
            let content_r = shift_r(cb);
            if clip_path_uses_shape_mask {
                let mut geom = super::borders::build_border_clip_geometry(
                    box_node, st, elem_rect, pad_r, content_r,
                );
                geom.border_shape = Some(mango_css::values::BorderShape {
                    outer: st.clip_path().clone(),
                    outer_box: st.clip_path_box(),
                    inner: None,
                    inner_box: mango_css::values::GeometryBox::BorderBox,
                });
                list.push(DisplayCommand::PushShapeMask {
                    geometry: Box::new(geom),
                    mode: mango_paint::ShapeMaskMode::BorderShapeOuter,
                });
            } else {
                let cp_rect = match st.clip_path_box() {
                    mango_css::values::GeometryBox::PaddingBox => pad_r,
                    mango_css::values::GeometryBox::ContentBox => content_r,
                    mango_css::values::GeometryBox::MarginBox => {
                        shift_r(box_node.dimensions.margin_box())
                    }
                    mango_css::values::GeometryBox::HalfBorderBox => Rect::new(
                        (elem_rect.x() + pad_r.x()) * 0.5,
                        (elem_rect.y() + pad_r.y()) * 0.5,
                        (elem_rect.width() + pad_r.width()) * 0.5,
                        (elem_rect.height() + pad_r.height()) * 0.5,
                    ),
                    mango_css::values::GeometryBox::BorderBox => elem_rect,
                };
                list.push(DisplayCommand::PushClipPath {
                    clip_path: Box::new(st.clip_path().clone()),
                    rect: cp_rect,
                });
            }
        }

        if push_filter {
            list.push(DisplayCommand::PushFilter {
                filters: st.filter().to_vec(),
                rect: elem_rect,
            });
        }

        if push_backdrop {
            list.push(DisplayCommand::PushBackdropFilter {
                filters: st.backdrop_filter().to_vec(),
                rect: elem_rect,
            });
        }
    }

    render_layout_box_inner(
        box_node,
        list,
        parent_opacity,
        offset_x,
        offset_y,
        scroll_x,
        scroll_y,
        scroll_viewport,
        table_rect,
        escaped_scroll_x,
        escaped_scroll_y,
        sticky_cb,
        skip_html_bg,
        skip_body_bg,
        is_stacking_context,
        parent_clip_text,
    );

    if push_backdrop {
        list.push(DisplayCommand::PopBackdropFilter);
    }
    if push_filter {
        list.push(DisplayCommand::PopFilter);
    }
    if push_clip_path {
        if clip_path_uses_shape_mask {
            list.push(DisplayCommand::PopShapeMask);
        } else {
            list.push(DisplayCommand::PopClipPath);
        }
    }
    if pushed_clip_cmd {
        list.push(DisplayCommand::PopClip);
    }
    if transform_matrix.is_some() {
        list.push(DisplayCommand::PopTransform);
    }
    if push_blend {
        list.push(DisplayCommand::PopBlendMode);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_layout_box_inner(
    box_node: &LayoutBox,
    list: &mut DisplayList,
    parent_opacity: f32,
    offset_x: f32,
    offset_y: f32,
    scroll_x: f32,
    scroll_y: f32,
    scroll_viewport: StickyScrollViewports,
    table_rect: Option<Rect>,
    escaped_scroll_x: f32,
    escaped_scroll_y: f32,
    sticky_cb: Option<StickyContainingBlock>,
    skip_html_bg: bool,
    skip_body_bg: bool,
    is_stacking_context: bool,
    parent_clip_text: Option<&Arc<ClipTextPaint>>,
) {
    let style = box_node.style.as_deref();
    let is_visible = style.is_none_or(|s| s.is_visible());
    let opacity = style.map_or(1.0, |s| s.opacity) * parent_opacity;

    if opacity <= 0.001 {
        return;
    }

    let orig_pad_box = box_node.dimensions.padding_box();
    let pad_box = Rect::new(
        orig_pad_box.x() + offset_x,
        orig_pad_box.y() + offset_y,
        orig_pad_box.width(),
        orig_pad_box.height(),
    );

    let orig_border_box = box_node.dimensions.border_box();
    let border_box = Rect::new(
        orig_border_box.x() + offset_x,
        orig_border_box.y() + offset_y,
        orig_border_box.width(),
        orig_border_box.height(),
    );

    let content_x = box_node.dimensions.content.x() + offset_x;
    let content_y = box_node.dimensions.content.y() + offset_y;

    let content_box = Rect::new(
        content_x,
        content_y,
        box_node.dimensions.content.width(),
        box_node.dimensions.content.height(),
    );

    let is_modal_dialog = box_node.tag_name.as_deref() == Some("dialog")
        && box_node.get_attribute("open").is_some()
        && box_node.get_attribute("data-mango-modal") == Some("true");
    let is_auto_popover = box_node.get_attribute("data-mango-popover-open") == Some("true")
        || box_node.get_attribute(":popover-open") == Some("true");

    let _table_part_guard = super::table_parts::enter_table_if_needed(box_node);
    let is_text_node = matches!(box_node.box_type, BoxType::TextNode(_));
    let mut own_clip_text: Option<Arc<ClipTextPaint>> = None;
    if !is_text_node && (is_visible || is_modal_dialog || is_auto_popover) {
        let is_html = box_node
            .tag_name
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case("html"));
        let is_body = box_node
            .tag_name
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case("body"));
        let skip_this_bg = (skip_html_bg && is_html)
            || (skip_body_bg && is_body)
            || super::table_parts::is_suppressed_table_part(box_node);
        super::table_parts::paint_cell_table_part_backgrounds(
            box_node,
            style,
            border_box,
            pad_box,
            content_box,
            offset_x,
            offset_y,
            opacity,
            scroll_x,
            scroll_y,
            list,
        );
        if !skip_this_bg {
            paint_background(
                box_node,
                style,
                border_box,
                pad_box,
                content_box,
                opacity,
                scroll_x,
                scroll_y,
                false,
                list,
            );
            if is_visible && let Some(s) = style {
                own_clip_text = extract_clip_text_paint(s, border_box, opacity).map(Arc::new);
            }
        }
        if is_visible {
            paint_borders(box_node, style, border_box, opacity, list);
        }
    }
    let active_clip_text = own_clip_text.as_ref().or(parent_clip_text);

    if is_visible {
        paint_text(
            box_node,
            style,
            border_box,
            content_x,
            content_y,
            opacity,
            active_clip_text.map(Arc::as_ref),
            list,
        );
        paint_media(
            box_node, style, border_box, content_x, content_y, opacity, list,
        );

        let is_form_control = matches!(
            box_node.tag_name.as_deref(),
            Some("input" | "button" | "select" | "textarea" | "progress" | "meter")
        );
        if is_form_control {
            render_form_control(box_node, style, opacity, list, offset_x, offset_y);
        }

        let is_atomic = matches!(
            box_node.tag_name.as_deref(),
            Some("select" | "video" | "audio" | "canvas" | "progress" | "meter")
        );
        if is_atomic {
            return;
        }
    }

    let is_non_atomic_inline = matches!(
        box_node.box_type,
        BoxType::InlineNode | BoxType::TextNode(_)
    ) || box_node
        .style
        .as_ref()
        .is_some_and(|s| s.display == mango_css::values::Display::Inline);
    let current_sticky_cb = if box_node.is_anonymous() || is_non_atomic_inline {
        sticky_cb
    } else {
        let (scroll_right, scroll_bottom) = if box_node.is_scroll_container() {
            let (sw, sh) = box_node.scrollable_extent();
            (
                Some(pad_box.x() + sw - box_node.dimensions.padding.right),
                Some(pad_box.y() + sh - box_node.dimensions.padding.bottom),
            )
        } else {
            (None, None)
        };
        Some(StickyContainingBlock {
            rect: pad_box,
            scroll_right,
            scroll_bottom,
        })
    };
    paint_children_and_scrollbars(
        box_node,
        style,
        pad_box,
        offset_x,
        offset_y,
        scroll_x,
        scroll_y,
        opacity,
        list,
        scroll_viewport,
        table_rect,
        escaped_scroll_x,
        escaped_scroll_y,
        current_sticky_cb,
        skip_html_bg,
        skip_body_bg,
        is_stacking_context,
        active_clip_text,
    );
}
