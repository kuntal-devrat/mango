//! Global thread-safe canvas registry for DOM binding and layout blitting.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use super::context::Canvas2D;

static CANVAS_REGISTRY: OnceLock<RwLock<HashMap<u64, Canvas2D>>> = OnceLock::new();

fn canvas_registry() -> &'static RwLock<HashMap<u64, Canvas2D>> {
    CANVAS_REGISTRY.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Executes a closure with mutable access to a canvas, creating it if it doesn't exist.
pub fn with_canvas_mut<F, R>(node_id: u64, width: u32, height: u32, f: F) -> Option<R>
where
    F: FnOnce(&mut Canvas2D) -> R,
{
    let mut reg = canvas_registry().write().ok()?;
    use std::collections::hash_map::Entry;
    let canvas = match reg.entry(node_id) {
        Entry::Occupied(entry) => entry.into_mut(),
        Entry::Vacant(entry) => {
            let new_canvas = Canvas2D::new(width, height)?;
            entry.insert(new_canvas)
        }
    };
    Some(f(canvas))
}

/// Resizes a canvas in the registry, creating it with the new size if not present.
pub fn resize_canvas(node_id: u64, width: u32, height: u32) {
    if let Ok(mut reg) = canvas_registry().write() {
        if let Some(canvas) = reg.get_mut(&node_id) {
            canvas.resize(width, height);
        } else if let Some(canvas) = Canvas2D::new(width, height) {
            reg.insert(node_id, canvas);
        }
    }
}

/// Retrieves canvas pixel data in `0xAARRGGBB` format and dimensions for display list rendering.
pub fn get_canvas_pixels(node_id: u64) -> Option<(u32, u32, Vec<u32>)> {
    let reg = canvas_registry().read().ok()?;
    let canvas = reg.get(&node_id)?;
    Some((canvas.width, canvas.height, canvas.get_pixels()))
}

/// Retrieves canvas dimensions.
pub fn get_canvas_dimensions(node_id: u64) -> Option<(u32, u32)> {
    let reg = canvas_registry().read().ok()?;
    let canvas = reg.get(&node_id)?;
    Some((canvas.width, canvas.height))
}

/// Removes a canvas from the registry when its DOM node is recycled.
pub fn remove_canvas(node_id: u64) {
    if let Ok(mut reg) = canvas_registry().write() {
        reg.remove(&node_id);
    }
}

/// Removes every canvas backing store owned by one document.
pub fn remove_canvases_for_document(document_id: u64) {
    if let Ok(mut reg) = canvas_registry().write() {
        reg.retain(|key, _| (key >> 32) != document_id);
    }
}

/// Rectangular source or destination region for canvas-to-canvas draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasBlitRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Copies pixel contents from one canvas to another canvas with crop, scaling, transformation, and blending.
pub fn copy_canvas_to_canvas(src_id: u64, dst_id: u64, src: CanvasBlitRect, dst: CanvasBlitRect) {
    if src_id == dst_id
        || !src.x.is_finite()
        || !src.y.is_finite()
        || !src.width.is_finite()
        || !src.height.is_finite()
        || !dst.x.is_finite()
        || !dst.y.is_finite()
        || !dst.width.is_finite()
        || !dst.height.is_finite()
        || src.width <= 0.0
        || src.height <= 0.0
        || dst.width <= 0.0
        || dst.height <= 0.0
    {
        return;
    }
    let Ok(mut reg) = canvas_registry().write() else {
        return;
    };
    let Some(cropped_pixmap) = reg.get(&src_id).and_then(|c| {
        let pm = &c.pixmap;
        let pm_w = pm.width() as i32;
        let pm_h = pm.height() as i32;
        let sx = src.x.floor() as i32;
        let sy = src.y.floor() as i32;
        let sw = src.width.ceil() as i32;
        let sh = src.height.ceil() as i32;
        let cx0 = sx.max(0).min(pm_w);
        let cy0 = sy.max(0).min(pm_h);
        let cx1 = sx.saturating_add(sw).max(0).min(pm_w);
        let cy1 = sy.saturating_add(sh).max(0).min(pm_h);
        if cx1 <= cx0 || cy1 <= cy0 {
            return None;
        }
        let crop_rect =
            tiny_skia::IntRect::from_xywh(cx0, cy0, (cx1 - cx0) as u32, (cy1 - cy0) as u32)?;
        pm.clone_rect(crop_rect)
    }) else {
        return;
    };
    if let Some(dst_canvas) = reg.get_mut(&dst_id) {
        let src_w = cropped_pixmap.width() as f32;
        let src_h = cropped_pixmap.height() as f32;
        let scale_x = dst.width / src.width;
        let scale_y = dst.height / src.height;
        let dx_offset = if src.x < 0.0 { -src.x * scale_x } else { 0.0 };
        let dy_offset = if src.y < 0.0 { -src.y * scale_y } else { 0.0 };
        let eff_sx = if (src_w - src.width).abs() < 1.0 {
            scale_x
        } else {
            (dst.width - dx_offset) / src_w
        };
        let eff_sy = if (src_h - src.height).abs() < 1.0 {
            scale_y
        } else {
            (dst.height - dy_offset) / src_h
        };
        if !eff_sx.is_finite() || !eff_sy.is_finite() || eff_sx <= 0.0 || eff_sy <= 0.0 {
            return;
        }
        let is_identity_scale = (eff_sx - 1.0).abs() < 1e-4 && (eff_sy - 1.0).abs() < 1e-4;
        let paint = tiny_skia::PixmapPaint {
            quality: if is_identity_scale {
                tiny_skia::FilterQuality::Nearest
            } else {
                tiny_skia::FilterQuality::Bilinear
            },
            ..tiny_skia::PixmapPaint::default()
        };
        let transform = dst_canvas
            .state
            .transform
            .pre_translate(dst.x + dx_offset, dst.y + dy_offset)
            .pre_scale(eff_sx, eff_sy);
        dst_canvas
            .pixmap
            .draw_pixmap(0, 0, cropped_pixmap.as_ref(), &paint, transform, None);
    }
}

/// Clears all canvases from the registry.
pub fn clear_canvas_registry() {
    if let Ok(mut reg) = canvas_registry().write() {
        reg.clear();
    }
}
