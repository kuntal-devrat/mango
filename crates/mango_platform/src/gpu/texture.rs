use std::sync::{Arc, Mutex, OnceLock};

use bytemuck::{Pod, Zeroable};

// Surface uploads happen serially on the event thread. Reuse one high-water
// staging allocation across textures instead of allocating a full RGBA Vec for
// every tile and every dirty frame.
static PIXEL_UPLOAD_BUFFER: OnceLock<Mutex<Vec<u8>>> = OnceLock::new();

/// Vertex passed to the compositor quad pipeline.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct CompositorVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub opacity: f32,
}

impl CompositorVertex {
    pub const fn new(pos: [f32; 2], uv: [f32; 2], opacity: f32) -> Self {
        Self { pos, uv, opacity }
    }
}

/// Backwards-compatible alias for the compositor vertex format.
pub use CompositorVertex as QuadVertex;

/// An allocated GPU 2D texture with its dedicated bind group.
pub(super) struct GpuTexture {
    pub(super) texture: wgpu::Texture,
    pub(super) bind_group: Arc<wgpu::BindGroup>,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) version: u64,
}

impl GpuTexture {
    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        width: u32,
        height: u32,
        pixels: &[u32],
        is_opaque: bool,
    ) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Mango Compositor Texture"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = Arc::new(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Mango Texture BindGroup"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        }));

        let mut gpu_tex = Self {
            texture,
            bind_group,
            width: w,
            height: h,
            version: 0,
        };
        gpu_tex.upload_pixels(queue, pixels, is_opaque)?;
        Ok(gpu_tex)
    }

    pub(super) fn upload_pixels(
        &mut self,
        queue: &wgpu::Queue,
        pixels: &[u32],
        is_opaque: bool,
    ) -> Result<(), String> {
        if self.width == 0 || self.height == 0 {
            return Err("cannot upload a zero-sized GPU texture".to_string());
        }
        if pixels.is_empty() {
            return Err("cannot upload an empty GPU texture buffer".to_string());
        }
        let expected_len = (self.width as usize) * (self.height as usize);
        if pixels.len() < expected_len {
            return Err(format!(
                "GPU texture pixel buffer is too short: expected {expected_len}, got {}",
                pixels.len()
            ));
        }

        let mut bytes = PIXEL_UPLOAD_BUFFER
            .get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .map_err(|_| "GPU upload staging buffer poisoned".to_string())?;
        bytes.resize(expected_len * 4, 0);

        if is_opaque {
            // Fast path for 100% opaque page tiles
            for (chunk, &px) in bytes
                .as_mut_slice()
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(pixels.iter())
            {
                chunk[0] = ((px >> 16) & 0xFF) as u8;
                chunk[1] = ((px >> 8) & 0xFF) as u8;
                chunk[2] = (px & 0xFF) as u8;
                chunk[3] = 255;
            }
        } else {
            // For chrome UI, overlay, and promoted layers with alpha
            for (chunk, &px) in bytes
                .as_mut_slice()
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(pixels.iter())
            {
                let raw_alpha = ((px >> 24) & 0xFF) as u8;
                let alpha = if raw_alpha == 0 && (px & 0x00FFFFFF != 0) {
                    255
                } else {
                    raw_alpha
                };

                chunk[0] = ((px >> 16) & 0xFF) as u8;
                chunk[1] = ((px >> 8) & 0xFF) as u8;
                chunk[2] = (px & 0xFF) as u8;
                chunk[3] = alpha;
            }
        }

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width * 4),
                rows_per_image: Some(self.height),
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );

        Ok(())
    }
}

pub(super) struct QuadDraw {
    pub(super) bind_group: Arc<wgpu::BindGroup>,
    pub(super) vertices: [CompositorVertex; 6],
}
