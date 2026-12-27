//! Canvas 2D direct pixel manipulation, snapshot export, and framebuffer extraction.

use super::context::Canvas2D;
use crate::base64::base64_encode;

/// Rectangular dirty sub-region for `ImageData` reads and writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageDataRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Canvas2D {
    // --- Pixel Manipulation ---

    /// Extracts unpremultiplied RGBA byte array of the specified rectangle.
    pub fn get_image_data(&self, sx: i32, sy: i32, sw: u32, sh: u32) -> Vec<u8> {
        let Some(byte_len) = (sw as usize)
            .checked_mul(sh as usize)
            .and_then(|pixels| pixels.checked_mul(4))
        else {
            return Vec::new();
        };
        // Reject pathological single-buffer allocations (> 256 MiB)
        if byte_len > 256 * 1024 * 1024 {
            return Vec::new();
        }
        let mut out = vec![0u8; byte_len];
        let pixmap_data = self.pixmap.data();
        let w = self.width as usize;
        let h = self.height as i64;
        let sw_usize = sw as usize;

        for y in 0..sh as i64 {
            let src_y = sy as i64 + y;
            if src_y < 0 || src_y >= h {
                continue;
            }
            for x in 0..sw as i64 {
                let src_x = sx as i64 + x;
                if src_x < 0 || src_x >= w as i64 {
                    continue;
                }
                let src_idx = (src_y as usize * w + src_x as usize) * 4;
                let dst_idx = (y as usize * sw_usize + x as usize) * 4;
                let a = pixmap_data[src_idx + 3];
                if a == 0 {
                    out[dst_idx..dst_idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                } else if a == 255 {
                    out[dst_idx..dst_idx + 4].copy_from_slice(&pixmap_data[src_idx..src_idx + 4]);
                } else {
                    let a_f = a as f32 / 255.0;
                    let r = ((pixmap_data[src_idx] as f32 / a_f).min(255.0).round()) as u8;
                    let g = ((pixmap_data[src_idx + 1] as f32 / a_f).min(255.0).round()) as u8;
                    let b = ((pixmap_data[src_idx + 2] as f32 / a_f).min(255.0).round()) as u8;
                    out[dst_idx] = r;
                    out[dst_idx + 1] = g;
                    out[dst_idx + 2] = b;
                    out[dst_idx + 3] = a;
                }
            }
        }
        out
    }

    /// Writes raw RGBA byte data into the canvas buffer at `(dx, dy)`.
    pub fn put_image_data(&mut self, data: &[u8], dx: i32, dy: i32, dirty: ImageDataRect) {
        self.put_image_data_with_stride(data, 0, dx, dy, dirty);
    }

    /// Writes raw RGBA byte data with explicit source image width into the canvas buffer at `(dx, dy)`.
    pub fn put_image_data_with_stride(
        &mut self,
        data: &[u8],
        src_width: u32,
        dx: i32,
        dy: i32,
        dirty: ImageDataRect,
    ) {
        let ImageDataRect {
            x: dirty_x,
            y: dirty_y,
            width: dirty_w,
            height: dirty_h,
        } = dirty;
        let pm_data = self.pixmap.data_mut();
        let w = self.width as i64;
        let h = self.height as i64;

        let total_pixels = (data.len() / 4) as u64;
        let dirty_pixels = (dirty_w as u64).saturating_mul(dirty_h as u64);
        let src_w = if src_width > 0 {
            src_width as i64
        } else if total_pixels == dirty_pixels {
            dirty_w as i64
        } else if dirty_w > 0 && total_pixels > dirty_pixels {
            let denom = (dirty_y as i64 + dirty_h as i64).max(1) as u64;
            (total_pixels / denom).max(dirty_w as u64) as i64
        } else {
            dirty_w as i64
        };

        let y_start = (dirty_y as i64).max(0);
        let y_end = dirty_y as i64 + dirty_h as i64;
        let x_start = (dirty_x as i64).max(0);
        let x_end = dirty_x as i64 + dirty_w as i64;

        for y in y_start..y_end {
            let target_y = dy as i64 + y;
            if target_y < 0 || target_y >= h {
                continue;
            }
            for x in x_start..x_end {
                let target_x = dx as i64 + x;
                if target_x < 0 || target_x >= w {
                    continue;
                }
                let Some(src_pixel) = y.checked_mul(src_w).and_then(|r| r.checked_add(x)) else {
                    continue;
                };
                if src_pixel < 0 {
                    continue;
                }
                let Some(src_idx) = usize::try_from(src_pixel)
                    .ok()
                    .and_then(|p| p.checked_mul(4))
                else {
                    continue;
                };
                if src_idx.saturating_add(4) > data.len() {
                    continue;
                }
                let r = data[src_idx];
                let g = data[src_idx + 1];
                let b = data[src_idx + 2];
                let a = data[src_idx + 3];

                let dst_idx = (target_y as usize * self.width as usize + target_x as usize) * 4;
                if a == 0 {
                    pm_data[dst_idx..dst_idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                } else if a == 255 {
                    pm_data[dst_idx] = r;
                    pm_data[dst_idx + 1] = g;
                    pm_data[dst_idx + 2] = b;
                    pm_data[dst_idx + 3] = 255;
                } else {
                    let a_f = a as f32 / 255.0;
                    pm_data[dst_idx] = ((r as f32 * a_f).round()) as u8;
                    pm_data[dst_idx + 1] = ((g as f32 * a_f).round()) as u8;
                    pm_data[dst_idx + 2] = ((b as f32 * a_f).round()) as u8;
                    pm_data[dst_idx + 3] = a;
                }
            }
        }
    }

    /// Encodes the current canvas bitmap as a PNG base64 `data:` URI.
    pub fn to_data_url(&self, _mime_type: &str) -> String {
        let raw_rgba = self.get_image_data(0, 0, self.width, self.height);
        if let Some(img) = image::RgbaImage::from_raw(self.width, self.height, raw_rgba) {
            let mut png_bytes = Vec::new();
            let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
            if img.write_with_encoder(encoder).is_ok() {
                let b64 = base64_encode(&png_bytes);
                return format!("data:image/png;base64,{b64}");
            }
        }
        "data:image/png;base64,".to_string()
    }

    /// Converts the current canvas pixmap to row-major `0xAARRGGBB` pixels for framebuffer blitting.
    pub fn get_pixels(&self) -> Vec<u32> {
        let cap = (self.width as usize).saturating_mul(self.height as usize);
        let mut pixels = Vec::with_capacity(cap);
        for pixel in self.pixmap.pixels() {
            let a = pixel.alpha();
            if a == 0 {
                pixels.push(0);
            } else if a == 255 {
                pixels.push(
                    0xFF00_0000
                        | ((pixel.red() as u32) << 16)
                        | ((pixel.green() as u32) << 8)
                        | (pixel.blue() as u32),
                );
            } else {
                let a_f = a as f32 / 255.0;
                let r = ((pixel.red() as f32 / a_f).min(255.0).round()) as u32;
                let g = ((pixel.green() as f32 / a_f).min(255.0).round()) as u32;
                let b = ((pixel.blue() as f32 / a_f).min(255.0).round()) as u32;
                pixels.push(((a as u32) << 24) | (r << 16) | (g << 8) | b);
            }
        }
        pixels
    }
}
