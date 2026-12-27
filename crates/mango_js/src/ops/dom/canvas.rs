use crate::op_compat::OpState;
use mango_html::dom::node_id_from_js;

use crate::dom_bindings::{DomDirtyFlag, SharedDocument};

// ── Canvas 2D Ops ────────────────────────────────────────────────────────────

/// Resolves a JS node handle to the document-scoped canvas backing-store key.
fn canvas_key(state: &mut OpState, node_id: u32) -> u64 {
    let Some(doc) = state.try_borrow::<SharedDocument>() else {
        return 0;
    };
    let doc = doc.borrow();
    // OffscreenCanvas uses synthetic ids with the high bit set; they are not
    // DOM handles and must not be decoded as arena indices. Namespace them by
    // document as well so two tabs cannot share a backing store.
    if node_id & 0x8000_0000 != 0 {
        return (doc.id() << 32) | u64::from(node_id);
    }
    doc.canvas_key(node_id_from_js(node_id)).unwrap_or(0)
}

pub fn op_mango_canvas_remove(state: &mut OpState, node_id: u32) {
    mango_canvas::remove_canvas(canvas_key(state, node_id));
}

pub fn op_mango_canvas_resize(state: &mut OpState, node_id: u32, width: u32, height: u32) {
    mango_canvas::resize_canvas(canvas_key(state, node_id), width, height);
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_canvas_set_fill_style(
    state: &mut OpState,
    node_id: u32,
    color_str: String,
) {
    let color = mango_css::Value::parse_color(&color_str).unwrap_or(mango_core::Color::BLACK);
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_fill_style(color);
    });
}

pub fn op_mango_canvas_set_stroke_style(
    state: &mut OpState,
    node_id: u32,
    color_str: String,
) {
    let color = mango_css::Value::parse_color(&color_str).unwrap_or(mango_core::Color::BLACK);
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_stroke_style(color);
    });
}

pub fn op_mango_canvas_set_line_width(state: &mut OpState, node_id: u32, width: f32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_line_width(width);
    });
}

pub fn op_mango_canvas_set_line_cap(state: &mut OpState, node_id: u32, cap: String) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_line_cap(&cap);
    });
}

pub fn op_mango_canvas_set_line_join(state: &mut OpState, node_id: u32, join: String) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_line_join(&join);
    });
}

pub fn op_mango_canvas_set_miter_limit(state: &mut OpState, node_id: u32, limit: f32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_miter_limit(limit);
    });
}

pub fn op_mango_canvas_set_global_alpha(state: &mut OpState, node_id: u32, alpha: f32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_global_alpha(alpha);
    });
}

pub fn op_mango_canvas_set_font(state: &mut OpState, node_id: u32, font: String) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_font(&font);
    });
}

pub fn op_mango_canvas_set_text_align(state: &mut OpState, node_id: u32, align: String) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_text_align(&align);
    });
}

pub fn op_mango_canvas_set_text_baseline(
    state: &mut OpState,
    node_id: u32,
    baseline: String,
) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.set_text_baseline(&baseline);
    });
}

pub fn op_mango_canvas_fill_rect(
    state: &mut OpState,
    node_id: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.fill_rect(x, y, w, h);
    });
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_canvas_stroke_rect(
    state: &mut OpState,
    node_id: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.stroke_rect(x, y, w, h);
    });
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_canvas_clear_rect(
    state: &mut OpState,
    node_id: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.clear_rect(x, y, w, h);
    });
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_canvas_begin_path(state: &mut OpState, node_id: u32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.begin_path();
    });
}

pub fn op_mango_canvas_close_path(state: &mut OpState, node_id: u32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.close_path();
    });
}

pub fn op_mango_canvas_move_to(state: &mut OpState, node_id: u32, x: f32, y: f32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.move_to(x, y);
    });
}

pub fn op_mango_canvas_line_to(state: &mut OpState, node_id: u32, x: f32, y: f32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.line_to(x, y);
    });
}

pub fn op_mango_canvas_arc(
    state: &mut OpState,
    node_id: u32,
    x: f32,
    y: f32,
    r: f32,
    sa: f32,
    ea: f32,
    ccw: bool,
) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.arc(x, y, r, sa, ea, ccw);
    });
}

pub fn op_mango_canvas_fill(state: &mut OpState, node_id: u32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.fill();
    });
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_canvas_stroke(state: &mut OpState, node_id: u32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.stroke();
    });
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_canvas_fill_text(
    state: &mut OpState,
    node_id: u32,
    text: String,
    x: f32,
    y: f32,
) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.fill_text(&text, x, y, None);
    });
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_canvas_stroke_text(
    state: &mut OpState,
    node_id: u32,
    text: String,
    x: f32,
    y: f32,
) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.stroke_text(&text, x, y, None);
    });
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_canvas_measure_text(
    state: &mut OpState,
    node_id: u32,
    text: String,
) -> f32 {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.measure_text(&text)
    })
    .unwrap_or(0.0)
}

pub fn op_mango_canvas_save(state: &mut OpState, node_id: u32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.save();
    });
}

pub fn op_mango_canvas_restore(state: &mut OpState, node_id: u32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.restore();
    });
}

pub fn op_mango_canvas_translate(state: &mut OpState, node_id: u32, x: f32, y: f32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.translate(x, y);
    });
}

pub fn op_mango_canvas_rotate(state: &mut OpState, node_id: u32, angle: f32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.rotate(angle);
    });
}

pub fn op_mango_canvas_scale(state: &mut OpState, node_id: u32, sx: f32, sy: f32) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.scale(sx, sy);
    });
}

pub fn op_mango_canvas_get_image_data(
    state: &mut OpState,
    node_id: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Vec<u8> {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.get_image_data(x as i32, y as i32, w, h)
    })
    .unwrap_or_else(|| {
        let len = (w as usize)
            .checked_mul(h as usize)
            .and_then(|n| n.checked_mul(4))
            .filter(|&bytes| bytes <= 256 * 1024 * 1024)
            .unwrap_or(0);
        vec![0u8; len]
    })
}

pub fn op_mango_canvas_put_image_data(
    state: &mut OpState,
    node_id: u32,
    data: Vec<u8>,
    dx: i32,
    dy: i32,
    dirty_x: i32,
    dirty_y: i32,
    dirty_w: u32,
    dirty_h: u32,
    src_width: u32,
) {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.put_image_data_with_stride(
            &data,
            src_width,
            dx,
            dy,
            mango_canvas::ImageDataRect {
                x: dirty_x,
                y: dirty_y,
                width: dirty_w,
                height: dirty_h,
            },
        );
    });
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}

pub fn op_mango_canvas_to_data_url(state: &mut OpState, node_id: u32) -> String {
    mango_canvas::with_canvas_mut(canvas_key(state, node_id), 300, 150, |c| {
        c.to_data_url("image/png")
    })
    .unwrap_or_default()
}

pub fn op_mango_canvas_draw_canvas(
    state: &mut OpState,
    target_id: u32,
    source_id: u32,
    sx: f32,
    sy: f32,
    sw: f32,
    sh: f32,
    dx: f32,
    dy: f32,
    dw: f32,
    dh: f32,
) {
    let target_key = canvas_key(state, target_id);
    let source_key = canvas_key(state, source_id);
    mango_canvas::copy_canvas_to_canvas(
        source_key,
        target_key,
        mango_canvas::CanvasBlitRect {
            x: sx,
            y: sy,
            width: sw,
            height: sh,
        },
        mango_canvas::CanvasBlitRect {
            x: dx,
            y: dy,
            width: dw,
            height: dh,
        },
    );
    if let Some(dirty) = state.try_borrow::<DomDirtyFlag>() {
        *dirty.borrow_mut() = true;
    }
}
