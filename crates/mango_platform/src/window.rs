//! Window creation and pixel buffer management.
//!
//! Wraps `winit` for cross-platform window creation and `softbuffer` for
//! presenting a CPU-rendered pixel buffer to the screen.

use std::num::NonZeroU32;
use std::sync::Arc;

use softbuffer::{Context, Surface};
use winit::dpi::LogicalSize;
use winit::window::Window;

use mango_core::Color;

/// Manages the pixel buffer that backs the window surface.
///
/// The rendering pipeline writes pixels into the buffer, then
/// [`PixelBuffer::present`] copies the buffer to the window.
pub struct PixelBuffer {
    _context: Context<Arc<Window>>,
    surface: Surface<Arc<Window>, Arc<Window>>,
    width: u32,
    height: u32,
}

impl PixelBuffer {
    /// Creates a new pixel buffer backed by the given window.
    pub fn new(window: Arc<Window>) -> Self {
        let context = Context::new(window.clone()).expect("failed to create softbuffer context");
        let surface = Surface::new(&context, window.clone()).expect("failed to create surface");
        let size = window.inner_size();

        let mut pb = Self {
            _context: context,
            surface,
            width: size.width.max(1),
            height: size.height.max(1),
        };
        pb.resize(size.width, size.height);
        pb
    }

    /// Resizes the backing buffer. Call this when the window is resized.
    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        self.width = width;
        self.height = height;

        if let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height))
            && let Err(e) = self.surface.resize(w, h)
        {
            log::warn!("failed to resize surface: {e}");
        }
    }

    /// Returns the current buffer dimensions.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Gets a mutable buffer, executes the drawing closure, then presents.
    ///
    /// The closure receives a mutable slice of `u32` pixels (0xRRGGBB format)
    /// and the (width, height) of the buffer.
    pub fn draw<F>(&mut self, f: F)
    where
        F: FnOnce(&mut [u32], u32, u32),
    {
        let mut buffer = match self.surface.buffer_mut() {
            Ok(b) => b,
            Err(e) => {
                log::warn!("failed to get softbuffer buffer: {e}");
                return;
            }
        };
        f(&mut buffer, self.width, self.height);
        if let Err(e) = buffer.present() {
            log::warn!("failed to present softbuffer buffer: {e}");
        }
    }
}

/// Unified presentation surface that manages either hardware GPU compositing via `wgpu`
/// or high-speed software compositing via `softbuffer`.
pub enum WindowSurface {
    #[cfg(feature = "gpu")]
    Gpu {
        compositor: Box<crate::gpu::GpuCompositor>,
        window: Arc<Window>,
    },
    Software {
        pixel_buffer: PixelBuffer,
        compositor: mango_render::SoftwareCompositor,
    },
    Transitioning,
}

impl WindowSurface {
    /// Creates a new window surface, attempting hardware GPU initialization first
    /// when the `gpu` feature is enabled, and cleanly falling back to software tile compositing.
    pub fn new(window: Arc<Window>) -> Self {
        #[cfg(feature = "gpu")]
        {
            match crate::gpu::GpuCompositor::new(window.clone()) {
                Ok(gpu) => {
                    log::info!("Hardware GPU Compositor active (wgpu) 🚀");
                    return Self::Gpu {
                        compositor: Box::new(gpu),
                        window,
                    };
                }
                Err(err) => {
                    log::info!(
                        "GPU Compositor unavailable ({}), using software compositor",
                        err
                    );
                }
            }
        }
        let pixel_buffer = PixelBuffer::new(window);
        let compositor = mango_render::SoftwareCompositor::new();
        Self::Software {
            pixel_buffer,
            compositor,
        }
    }

    /// Resizes the surface when the window changes size.
    pub fn resize(&mut self, width: u32, height: u32) {
        match self {
            #[cfg(feature = "gpu")]
            Self::Gpu { compositor, .. } => compositor.resize(width, height),
            Self::Software { pixel_buffer, .. } => pixel_buffer.resize(width, height),
            Self::Transitioning => {}
        }
    }

    /// Returns the current surface dimensions in pixels.
    pub fn size(&self) -> (u32, u32) {
        match self {
            #[cfg(feature = "gpu")]
            Self::Gpu { compositor, .. } => (compositor.width, compositor.height),
            Self::Software { pixel_buffer, .. } => pixel_buffer.size(),
            Self::Transitioning => (0, 0),
        }
    }

    /// Returns `true` if this surface is backed by a hardware GPU device.
    pub fn is_gpu(&self) -> bool {
        #[cfg(feature = "gpu")]
        {
            matches!(self, Self::Gpu { .. })
        }
        #[cfg(not(feature = "gpu"))]
        {
            false
        }
    }

    /// Composites the entire layer tree and presents the frame.
    pub fn composite_and_present(
        &mut self,
        layers: &mango_render::layer::LayerTree,
        bg_color: Color,
    ) -> Result<(), String> {
        match self {
            #[cfg(feature = "gpu")]
            Self::Gpu { compositor, window } => {
                if let Err(err) = compositor.render(layers, bg_color) {
                    log::warn!("GPU compositor failed; switching to software presentation: {err}");
                    let win = window.clone();
                    // Explicitly drop GPU compositor and its swapchain/surface first
                    // before softbuffer acquires the native window surface.
                    let old_state = std::mem::replace(self, Self::Transitioning);
                    drop(old_state);
                    let mut pixel_buffer = PixelBuffer::new(win);
                    let comp = mango_render::SoftwareCompositor::new();
                    pixel_buffer.draw(|buffer, w, h| {
                        comp.composite(layers, buffer, w, h, bg_color);
                    });
                    *self = Self::Software {
                        pixel_buffer,
                        compositor: comp,
                    };
                    return Ok(());
                }
                Ok(())
            }
            Self::Software {
                pixel_buffer,
                compositor,
            } => {
                pixel_buffer.draw(|buffer, w, h| {
                    compositor.composite(layers, buffer, w, h, bg_color);
                });
                Ok(())
            }
            Self::Transitioning => Ok(()),
        }
    }

    /// Presents a display list directly to the screen (matching the headless renderer output 1:1).
    pub fn present_display_list(
        &mut self,
        dl: &mango_render::display_list::DisplayList,
        bg_color: Color,
    ) -> Result<(), String> {
        match self {
            #[cfg(feature = "gpu")]
            Self::Gpu { compositor, window } => {
                if let Err(err) = compositor.render_display_list(dl, bg_color) {
                    log::warn!(
                        "GPU presentation failed; switching to software presentation: {err}"
                    );
                    let win = window.clone();
                    // Explicitly drop GPU compositor and its swapchain/surface first
                    let old_state = std::mem::replace(self, Self::Transitioning);
                    drop(old_state);
                    let mut pixel_buffer = PixelBuffer::new(win);
                    pixel_buffer.draw(|buffer, w, h| {
                        if let Some(wr_pixels) = mango_render::render_with_webrender(dl, w, h)
                            && wr_pixels.len() == buffer.len()
                        {
                            buffer.copy_from_slice(&wr_pixels);
                            return;
                        }
                        buffer.fill(bg_color.to_rgb_u32());
                        mango_render::painter::paint(dl, buffer, w, h);
                    });
                    *self = Self::Software {
                        pixel_buffer,
                        compositor: mango_render::SoftwareCompositor::new(),
                    };
                    return Ok(());
                }
                Ok(())
            }
            Self::Software { pixel_buffer, .. } => {
                pixel_buffer.draw(|buffer, w, h| {
                    if let Some(wr_pixels) = mango_render::render_with_webrender(dl, w, h)
                        && wr_pixels.len() == buffer.len()
                    {
                        buffer.copy_from_slice(&wr_pixels);
                        return;
                    }
                    buffer.fill(bg_color.to_rgb_u32());
                    mango_render::painter::paint(dl, buffer, w, h);
                });
                Ok(())
            }
            Self::Transitioning => Ok(()),
        }
    }
}

/// Creates the Mango browser window with default settings.
///
/// Returns the window and a suggested initial size.
pub fn create_window(event_loop: &winit::event_loop::ActiveEventLoop) -> Arc<Window> {
    #[allow(unused_mut)]
    let mut attrs = Window::default_attributes()
        .with_title("🥭 Mango")
        .with_inner_size(LogicalSize::new(1024.0, 768.0))
        .with_min_inner_size(LogicalSize::new(400.0, 300.0))
        .with_transparent(true);

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use winit::platform::wayland::WindowAttributesExtWayland;
        use winit::platform::x11::WindowAttributesExtX11;
        attrs = WindowAttributesExtWayland::with_name(attrs, "mango", "Mango");
        attrs = WindowAttributesExtX11::with_name(attrs, "mango", "Mango");
    }

    let window = event_loop
        .create_window(attrs)
        .expect("failed to create window");
    Arc::new(window)
}
