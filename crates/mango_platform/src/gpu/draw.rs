use mango_core::Color;

use super::{CompositorVertex, GpuCompositor, GpuTexture};

impl GpuCompositor {
    /// Rasterizes a full display list and presents it directly to the window surface via the GPU pipeline.
    pub fn render_display_list(
        &mut self,
        dl: &mango_render::display_list::DisplayList,
        bg_color: Color,
    ) -> Result<(), String> {
        let w = self.width;
        let h = self.height;
        if w == 0 || h == 0 {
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

        self.frame_pixels.resize((w as usize) * (h as usize), 0);
        self.frame_pixels.fill(bg_color.to_rgb_u32());
        mango_render::painter::paint(dl, &mut self.frame_pixels, w, h);

        let layout = &self.bind_group_layout;
        let sampler = &self.sampler;
        if let Some(tex) = &mut self.frame_texture {
            if tex.width != w || tex.height != h {
                *tex = GpuTexture::new(
                    &self.device,
                    &self.queue,
                    layout,
                    sampler,
                    w,
                    h,
                    &self.frame_pixels,
                    true,
                )?;
            } else {
                tex.upload_pixels(&self.queue, &self.frame_pixels, true)?;
            }
        } else {
            self.frame_texture = Some(GpuTexture::new(
                &self.device,
                &self.queue,
                layout,
                sampler,
                w,
                h,
                &self.frame_pixels,
                true,
            )?);
        }

        let clear_color = wgpu::Color {
            r: bg_color.r as f64 / 255.0,
            g: bg_color.g as f64 / 255.0,
            b: bg_color.b as f64 / 255.0,
            a: bg_color.a as f64 / 255.0,
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Mango Display List Encoder"),
            });

        if let Some(tex) = &self.frame_texture {
            let verts = make_quad_vertices(-1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 1.0, 1.0, 1.0);
            if self.vertex_buffer.is_none() || self.vertex_buffer_capacity < 6 {
                self.vertex_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Mango Compositor Vertex Buffer"),
                    size: (6 * std::mem::size_of::<CompositorVertex>()) as wgpu::BufferAddress,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
                self.vertex_buffer_capacity = 6;
            }

            if let Some(vb) = &self.vertex_buffer {
                self.queue.write_buffer(vb, 0, bytemuck::cast_slice(&verts));
            }

            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Mango Display List Pass"),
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
                pass.set_bind_group(0, &*tex.bind_group, &[]);
                pass.draw(0..6, 0..1);
            }
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);

        Ok(())
    }
}

/// Generates 6 vertices forming two triangles for an NDC-space rectangle and UV bounds.
pub(super) fn make_quad_vertices(
    ndc_x0: f32,
    ndc_y0: f32,
    ndc_x1: f32,
    ndc_y1: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    opacity: f32,
) -> [CompositorVertex; 6] {
    [
        // Triangle 1
        CompositorVertex::new([ndc_x0, ndc_y0], [u0, v0], opacity),
        CompositorVertex::new([ndc_x0, ndc_y1], [u0, v1], opacity),
        CompositorVertex::new([ndc_x1, ndc_y1], [u1, v1], opacity),
        // Triangle 2
        CompositorVertex::new([ndc_x0, ndc_y0], [u0, v0], opacity),
        CompositorVertex::new([ndc_x1, ndc_y1], [u1, v1], opacity),
        CompositorVertex::new([ndc_x1, ndc_y0], [u1, v0], opacity),
    ]
}
