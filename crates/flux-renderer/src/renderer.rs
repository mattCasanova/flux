//! The renderer: the GPU, and the window's surface set up to draw
//! into. Taken from the old renderer's `core/gpu.rs` and
//! `core/render_pass.rs`.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::color::Color;
use crate::constants::{CLEAR_LABEL, DEVICE_LABEL, POWER_PREFERENCE};
use crate::error::RenderError;
use crate::surface;

/// Draws into one window.
#[derive(Debug)]
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

impl Renderer {
    /// Set up the GPU to draw into `window`, which is `width` by
    /// `height` pixels. The renderer keeps `window` as long as it
    /// draws into it.
    ///
    /// # Errors
    ///
    /// When the window gives no surface, no GPU can draw to it, or the
    /// GPU will not open.
    pub fn new<W>(window: W, width: u32, height: u32) -> Result<Self, RenderError>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let surface = instance
            .create_surface(window)
            .map_err(|error| RenderError::Surface(error.into()))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: POWER_PREFERENCE,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .map_err(|error| RenderError::Adapter(error.into()))?;
        log::info!("GPU: {}", adapter.get_info().name);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some(DEVICE_LABEL),
            ..Default::default()
        }))
        .map_err(|error| RenderError::Device(error.into()))?;
        let config = surface::config(&surface, &adapter, width, height)?;
        surface.configure(&device, &config);
        Ok(Self {
            surface,
            device,
            queue,
            config,
        })
    }

    /// Draw at the window's new size, in pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        // A minimized window can be zero wide; a surface cannot.
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Paint the whole window `color` and show it.
    pub fn clear(&self, color: Color) {
        let Some(frame) = self.next_frame() else {
            return;
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some(CLEAR_LABEL),
            });
        // The pass does nothing but clear: it ends as soon as it begins.
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(CLEAR_LABEL),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color.to_wgpu()),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            ..Default::default()
        }));
        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }

    /// The texture to draw the next frame into, or None when this
    /// frame is to be skipped.
    fn next_frame(&self) -> Option<wgpu::SurfaceTexture> {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
            // The window is hidden or the GPU was slow.
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => None,
            // The surface changed under us: set it up again and draw
            // the next frame.
            wgpu::CurrentSurfaceTexture::Outdated => {
                log::info!("the window's surface was out of date: set up again");
                self.surface.configure(&self.device, &self.config);
                None
            }
            other => {
                log::error!("no frame to draw into: {other:?}");
                None
            }
        }
    }
}
