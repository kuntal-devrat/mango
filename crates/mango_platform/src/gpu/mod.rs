//! Hardware-accelerated GPU Compositor powered by `wgpu`.
//!
//! Merges rasterized UI layers and page tiles directly in GPU memory.
//! Enables 60+ FPS buttery-smooth scrolling with zero CPU re-rasterization during scroll,
//! automatic multi-backend support (Vulkan, Metal, DirectX 12, WebGPU), and resilient
//! swapchain / surface recovery.

use std::collections::HashMap;
use std::sync::Arc;

use mango_core::{Color, Rect};
use mango_render::layer::LayerTree;
use mango_render::tile::TileCoord;
use winit::window::Window;

mod draw;
mod texture;

use draw::make_quad_vertices;
pub use texture::{CompositorVertex, QuadVertex};
use texture::{GpuTexture, QuadDraw};

/// The hardware-accelerated GPU compositor powered by `wgpu`.
pub struct GpuCompositor {
    tile_textures: HashMap<TileCoord, GpuTexture>,
    promoted_textures: HashMap<u64, GpuTexture>,
    chrome_texture: Option<GpuTexture>,
    overlay_texture: Option<GpuTexture>,
    frame_texture: Option<GpuTexture>,
    frame_pixels: Vec<u32>,
    vertex_buffer: Option<wgpu::Buffer>,
    vertex_buffer_capacity: usize,
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pub(super) surface: wgpu::Surface<'static>,
    pub(super) config: wgpu::SurfaceConfiguration,
    pub(super) queue: wgpu::Queue,
    pub(super) device: wgpu::Device,
    pub width: u32,
    pub height: u32,
}

impl Drop for GpuCompositor {
    fn drop(&mut self) {
        self.tile_textures.clear();
        self.promoted_textures.clear();
        self.chrome_texture = None;
        self.overlay_texture = None;
        self.frame_texture = None;
        self.frame_pixels.clear();
        self.vertex_buffer = None;
    }
}

impl GpuCompositor {
    /// Attempts to initialize the hardware GPU compositor for the given window.
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::default();

        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("Failed to create wgpu surface: {e}"))?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| format!("Failed to find a compatible GPU adapter: {e}"))?;

        let info = adapter.get_info();
        log::info!(
            "wgpu adapter selected: {} ({:?}) via {:?}",
            info.name,
            info.device_type,
            info.backend
        );

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Mango GPU Device"),
            ..Default::default()
        }))
        .map_err(|e| format!("Failed to request wgpu device: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let first_format = caps
            .formats
            .first()
            .copied()
            .ok_or_else(|| "Surface reported no supported texture formats".to_string())?;
        let texture_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(first_format);

        let first_alpha = caps
            .alpha_modes
            .first()
            .copied()
            .ok_or_else(|| "Surface reported no supported alpha modes".to_string())?;
        let alpha_mode = if caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
        {
            wgpu::CompositeAlphaMode::PreMultiplied
        } else if caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PostMultiplied)
        {
            wgpu::CompositeAlphaMode::PostMultiplied
        } else {
            first_alpha
        };

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: texture_format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let shader_src = include_str!("../shaders/compositor.wgsl");
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mango Compositor Shader"),
            source: wgpu::ShaderSource::Wgsl(shader_src.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Mango Texture BindGroup Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Mango Compositor Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            ..Default::default()
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Mango Compositor Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<CompositorVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: 8,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: 16,
                            shader_location: 2,
                            format: wgpu::VertexFormat::Float32,
                        },
                    ],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: texture_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Mango Compositor Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Ok(Self {
            tile_textures: HashMap::new(),
            promoted_textures: HashMap::new(),
            chrome_texture: None,
            overlay_texture: None,
            frame_texture: None,
            frame_pixels: Vec::new(),
            vertex_buffer: None,
            vertex_buffer_capacity: 0,
            pipeline,
            bind_group_layout,
            sampler,
            surface,
            config,
            queue,
            device,
            width,
            height,
        })
    }

    /// Resizes the GPU swapchain surface.
    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }

    /// Composites the layer tree and presents to the window surface.
    pub fn render(&mut self, layers: &LayerTree, bg_color: Color) -> Result<(), String> {
        if self.width == 0 || self.height == 0 {
            return Ok(());
        }

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                match self.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(frame)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                    other => {
                        return Err(format!(
                            "Surface acquire failed after reconfigure: {other:?}"
                        ));
                    }
                }
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("Surface validation error".to_string());
            }
        };

        let clear_color = wgpu::Color {
            r: bg_color.r as f64 / 255.0,
            g: bg_color.g as f64 / 255.0,
            b: bg_color.b as f64 / 255.0,
            a: bg_color.a as f64 / 255.0,
        };

        let w_f32 = self.width as f32;
        let h_f32 = self.height as f32;
        let mut quads: Vec<QuadDraw> = Vec::new();

        // 1. Prepare Page Layer Tiles
        let page = &layers.page_layer;
        let page_clip = page.bounds;

        if let Some(grid) = &page.tile_grid {
            let scroll_x = page.scroll_offset.0;
            let scroll_y = page.scroll_offset.1;

            let visible_viewport =
                Rect::new(scroll_x, scroll_y, page_clip.width(), page_clip.height());

            let visible_coords = grid.visible_tile_coords(visible_viewport, 0);
            let visible_set: std::collections::HashSet<TileCoord> =
                visible_coords.iter().copied().collect();
            self.tile_textures
                .retain(|coord, _| visible_set.contains(coord));

            for coord in visible_coords {
                if let Some(tile) = grid.get_tile(coord) {
                    // Skip tiles that have never completed a raster pass to prevent
                    // flashing black or blank placeholder rects over the clear color.
                    if tile.version == 0 && tile.dirty {
                        continue;
                    }

                    let layout = &self.bind_group_layout;
                    let sampler = &self.sampler;
                    let gpu_tex = match self.tile_textures.entry(coord) {
                        std::collections::hash_map::Entry::Occupied(entry) => {
                            let tex = entry.into_mut();
                            if tex.width != tile.width || tex.height != tile.height {
                                let mut new_tex = GpuTexture::new(
                                    &self.device,
                                    &self.queue,
                                    layout,
                                    sampler,
                                    tile.width,
                                    tile.height,
                                    &tile.pixels,
                                    true,
                                )?;
                                new_tex.version = tile.version;
                                *tex = new_tex;
                            } else if tex.version != tile.version {
                                tex.upload_pixels(&self.queue, &tile.pixels, true)?;
                                tex.version = tile.version;
                            }
                            tex
                        }
                        std::collections::hash_map::Entry::Vacant(entry) => {
                            let mut tex = GpuTexture::new(
                                &self.device,
                                &self.queue,
                                layout,
                                sampler,
                                tile.width,
                                tile.height,
                                &tile.pixels,
                                true,
                            )?;
                            tex.version = tile.version;
                            entry.insert(tex)
                        }
                    };

                    let tile_rect_x = (tile.rect.x() - scroll_x + page_clip.x()).round();
                    let tile_rect_y = (tile.rect.y() - scroll_y + page_clip.y()).round();
                    let tile_w = tile.width as f32;
                    let tile_h = tile.height as f32;

                    // Integer-aligned clamp to page viewport bounds to avoid bleeding into toolbar
                    let clamp_x0 = tile_rect_x.max(page_clip.x());
                    let clamp_y0 = tile_rect_y.max(page_clip.y());
                    let clamp_x1 = (tile_rect_x + tile_w).min(page_clip.right());
                    let clamp_y1 = (tile_rect_y + tile_h).min(page_clip.bottom());

                    if clamp_x1 > clamp_x0 && clamp_y1 > clamp_y0 {
                        let u0 = (clamp_x0 - tile_rect_x) / tile_w;
                        let u1 = (clamp_x1 - tile_rect_x) / tile_w;
                        let v0 = (clamp_y0 - tile_rect_y) / tile_h;
                        let v1 = (clamp_y1 - tile_rect_y) / tile_h;

                        let ndc_x0 = (clamp_x0 / w_f32) * 2.0 - 1.0;
                        let ndc_y0 = 1.0 - (clamp_y0 / h_f32) * 2.0;
                        let ndc_x1 = (clamp_x1 / w_f32) * 2.0 - 1.0;
                        let ndc_y1 = 1.0 - (clamp_y1 / h_f32) * 2.0;

                        let verts =
                            make_quad_vertices(ndc_x0, ndc_y0, ndc_x1, ndc_y1, u0, v0, u1, v1, 1.0);
                        quads.push(QuadDraw {
                            bind_group: gpu_tex.bind_group.clone(),
                            vertices: verts,
                        });
                    }
                }
            }
        }

        // 2. Prepare Promoted Layers (e.g. will-change: transform / fixed positioning)
        let active_promoted: std::collections::HashSet<u64> = layers
            .promoted_layers
            .iter()
            .map(|layer| layer.id)
            .collect();
        self.promoted_textures
            .retain(|id, _| active_promoted.contains(id));
        for layer in &layers.promoted_layers {
            if let Some(pixels) = &layer.pixels {
                let lw = layer.bounds.width().max(1.0) as u32;
                let lh = layer.bounds.height().max(1.0) as u32;
                let layout = &self.bind_group_layout;
                let sampler = &self.sampler;
                let gpu_tex = match self.promoted_textures.entry(layer.id) {
                    std::collections::hash_map::Entry::Occupied(entry) => {
                        let tex = entry.into_mut();
                        if tex.width != lw || tex.height != lh {
                            let mut new_tex = GpuTexture::new(
                                &self.device,
                                &self.queue,
                                layout,
                                sampler,
                                lw,
                                lh,
                                pixels,
                                false,
                            )?;
                            new_tex.version = layer.version;
                            *tex = new_tex;
                        } else if tex.version != layer.version {
                            tex.upload_pixels(&self.queue, pixels, false)?;
                            tex.version = layer.version;
                        }
                        tex
                    }
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        let mut tex = GpuTexture::new(
                            &self.device,
                            &self.queue,
                            layout,
                            sampler,
                            lw,
                            lh,
                            pixels,
                            false,
                        )?;
                        tex.version = layer.version;
                        entry.insert(tex)
                    }
                };

                let (tx, ty) = if let Some(m) = layer.transform {
                    (m[4], m[5])
                } else {
                    (0.0, 0.0)
                };
                let lx = (layer.bounds.x() + tx).round();
                let ly = (layer.bounds.y() + ty).round();
                let lw_f = layer.bounds.width().round();
                let lh_f = layer.bounds.height().round();

                let clamp_x0 = lx.max(page_clip.x());
                let clamp_y0 = ly.max(page_clip.y());
                let clamp_x1 = (lx + lw_f).min(page_clip.right());
                let clamp_y1 = (ly + lh_f).min(page_clip.bottom());

                if clamp_x1 > clamp_x0 && clamp_y1 > clamp_y0 {
                    let u0 = (clamp_x0 - lx) / lw_f;
                    let u1 = (clamp_x1 - lx) / lw_f;
                    let v0 = (clamp_y0 - ly) / lh_f;
                    let v1 = (clamp_y1 - ly) / lh_f;

                    let ndc_x0 = (clamp_x0 / w_f32) * 2.0 - 1.0;
                    let ndc_y0 = 1.0 - (clamp_y0 / h_f32) * 2.0;
                    let ndc_x1 = (clamp_x1 / w_f32) * 2.0 - 1.0;
                    let ndc_y1 = 1.0 - (clamp_y1 / h_f32) * 2.0;

                    let verts = make_quad_vertices(
                        ndc_x0,
                        ndc_y0,
                        ndc_x1,
                        ndc_y1,
                        u0,
                        v0,
                        u1,
                        v1,
                        layer.opacity,
                    );
                    quads.push(QuadDraw {
                        bind_group: gpu_tex.bind_group.clone(),
                        vertices: verts,
                    });
                }
            }
        }

        // 3. Prepare Chrome Layer (overlay with transparent background)
        let chrome = &layers.chrome_layer;
        if let Some(chrome_pixels) = &chrome.pixels {
            let cw = chrome.bounds.width() as u32;
            let ch = chrome.bounds.height() as u32;
            let layout = &self.bind_group_layout;
            let sampler = &self.sampler;

            if let Some(tex) = &mut self.chrome_texture {
                if tex.width != cw || tex.height != ch {
                    let mut new_tex = GpuTexture::new(
                        &self.device,
                        &self.queue,
                        layout,
                        sampler,
                        cw,
                        ch,
                        chrome_pixels,
                        false,
                    )?;
                    new_tex.version = chrome.version;
                    *tex = new_tex;
                } else if tex.version != chrome.version {
                    tex.upload_pixels(&self.queue, chrome_pixels, false)?;
                    tex.version = chrome.version;
                }
            } else {
                let mut new_tex = GpuTexture::new(
                    &self.device,
                    &self.queue,
                    layout,
                    sampler,
                    cw,
                    ch,
                    chrome_pixels,
                    false,
                )?;
                new_tex.version = chrome.version;
                self.chrome_texture = Some(new_tex);
            }

            if let Some(tex) = &self.chrome_texture {
                let cx0 = chrome.bounds.x().round();
                let cy0 = chrome.bounds.y().round();
                let cx1 = cx0 + chrome.bounds.width().round();
                let cy1 = cy0 + chrome.bounds.height().round();

                let ndc_x0 = (cx0 / w_f32) * 2.0 - 1.0;
                let ndc_y0 = 1.0 - (cy0 / h_f32) * 2.0;
                let ndc_x1 = (cx1 / w_f32) * 2.0 - 1.0;
                let ndc_y1 = 1.0 - (cy1 / h_f32) * 2.0;

                let verts =
                    make_quad_vertices(ndc_x0, ndc_y0, ndc_x1, ndc_y1, 0.0, 0.0, 1.0, 1.0, 1.0);
                quads.push(QuadDraw {
                    bind_group: tex.bind_group.clone(),
                    vertices: verts,
                });
            }
        }

        // 4. Prepare Overlay Layer (if present)
        if let Some(overlay) = &layers.overlay_layer
            && let Some(overlay_pixels) = &overlay.pixels
        {
            let ow = overlay.bounds.width() as u32;
            let oh = overlay.bounds.height() as u32;
            let layout = &self.bind_group_layout;
            let sampler = &self.sampler;

            if let Some(tex) = &mut self.overlay_texture {
                if tex.width != ow || tex.height != oh {
                    let mut new_tex = GpuTexture::new(
                        &self.device,
                        &self.queue,
                        layout,
                        sampler,
                        ow,
                        oh,
                        overlay_pixels,
                        false,
                    )?;
                    new_tex.version = overlay.version;
                    *tex = new_tex;
                } else if tex.version != overlay.version {
                    tex.upload_pixels(&self.queue, overlay_pixels, false)?;
                    tex.version = overlay.version;
                }
            } else {
                let mut new_tex = GpuTexture::new(
                    &self.device,
                    &self.queue,
                    layout,
                    sampler,
                    ow,
                    oh,
                    overlay_pixels,
                    false,
                )?;
                new_tex.version = overlay.version;
                self.overlay_texture = Some(new_tex);
            }

            if let Some(tex) = &self.overlay_texture {
                let ox0 = overlay.bounds.x().round();
                let oy0 = overlay.bounds.y().round();
                let ox1 = ox0 + overlay.bounds.width().round();
                let oy1 = oy0 + overlay.bounds.height().round();

                let ndc_x0 = (ox0 / w_f32) * 2.0 - 1.0;
                let ndc_y0 = 1.0 - (oy0 / h_f32) * 2.0;
                let ndc_x1 = (ox1 / w_f32) * 2.0 - 1.0;
                let ndc_y1 = 1.0 - (oy1 / h_f32) * 2.0;

                let verts =
                    make_quad_vertices(ndc_x0, ndc_y0, ndc_x1, ndc_y1, 0.0, 0.0, 1.0, 1.0, 1.0);
                quads.push(QuadDraw {
                    bind_group: tex.bind_group.clone(),
                    vertices: verts,
                });
            }
        }

        // 5. Build and execute Render Pass
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Mango Compositor Encoder"),
            });

        if !quads.is_empty() {
            let total_vertices = quads.len() * 6;
            if self.vertex_buffer.is_none() || self.vertex_buffer_capacity < total_vertices {
                let new_cap = total_vertices.max(256);
                self.vertex_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Mango Compositor Vertex Buffer"),
                    size: (new_cap * std::mem::size_of::<CompositorVertex>())
                        as wgpu::BufferAddress,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
                self.vertex_buffer_capacity = new_cap;
            }

            let mut all_verts = Vec::with_capacity(total_vertices);
            for q in &quads {
                all_verts.extend_from_slice(&q.vertices);
            }
            if let Some(vb) = &self.vertex_buffer {
                self.queue
                    .write_buffer(vb, 0, bytemuck::cast_slice(&all_verts));
            }

            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Mango Compositor Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear_color),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                pass.set_pipeline(&self.pipeline);
                if let Some(vb) = &self.vertex_buffer {
                    pass.set_vertex_buffer(0, vb.slice(..));
                }

                for (i, q) in quads.iter().enumerate() {
                    pass.set_bind_group(0, &*q.bind_group, &[]);
                    let start = (i * 6) as u32;
                    let end = start + 6;
                    pass.draw(start..end, 0..1);
                }
            }
        } else {
            // Just clear the screen
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Mango Compositor Clear Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);

        Ok(())
    }
}
