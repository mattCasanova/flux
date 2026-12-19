//! Just enough GPU to paint the window one color. Taken from the old
//! renderer's `core/gpu.rs` and `core/render_pass.rs`.

use flux_window::{PixelSize, StartError, Window};

/// The GPU, and the window's surface set up to draw into.
pub(crate) struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

impl Gpu {
    /// Set up the GPU to draw into `window`.
    pub(crate) fn new(window: &Window) -> Result<Self, StartError> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))?;
        log::info!("GPU: {}", adapter.get_info().name);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("Flux"),
                ..Default::default()
            }))?;
        let config = surface_config(&surface, &adapter, window.pixel_size())?;
        surface.configure(&device, &config);
        Ok(Self {
            surface,
            device,
            queue,
            config,
        })
    }

    /// Draw at the window's new size.
    pub(crate) fn resize(&mut self, size: PixelSize) {
        // A minimized window can be zero wide; a surface cannot.
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Paint the whole window `color` and show it.
    pub(crate) fn clear(&self, color: wgpu::Color) {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            // The window is hidden or the GPU was slow: skip this frame.
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
            // The surface changed under us: set it up again and wait for
            // the next frame.
            wgpu::CurrentSurfaceTexture::Outdated => {
                log::info!("the window's surface was out of date: set up again");
                self.surface.configure(&self.device, &self.config);
                return;
            }
            other => {
                log::error!("no frame to draw into: {other:?}");
                return;
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("clear"),
            });
        // The pass does nothing but clear: it ends as soon as it begins.
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            ..Default::default()
        }));
        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }
}

/// How the surface is set up: a format that does not convert colors
/// to sRGB (Flux's colors are sRGB already), at `size`.
fn surface_config(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
    size: PixelSize,
) -> Result<wgpu::SurfaceConfiguration, StartError> {
    // Both lists are empty when the GPU cannot draw to the window.
    let caps = surface.get_capabilities(adapter);
    let format = caps
        .formats
        .iter()
        .find(|format| !format.is_srgb())
        .or_else(|| caps.formats.first())
        .copied()
        .ok_or("the GPU offers no pixel format for the window")?;
    let alpha_mode = caps
        .alpha_modes
        .first()
        .copied()
        .ok_or("the GPU offers no alpha mode for the window")?;
    Ok(wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: size.width.max(1),
        height: size.height.max(1),
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode,
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    })
}
