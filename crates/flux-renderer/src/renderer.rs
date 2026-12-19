use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::color::Color;
use crate::constants::{DEVICE_LABEL, FRAME_LABEL, POWER_PREFERENCE};
use crate::draw_list::DrawList;
use crate::error::RenderError;
use crate::quads::Quads;
use crate::surface;

#[derive(Debug)]
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    quads: Quads,
}

impl Renderer {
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
        let quads = Quads::new(&device, config.format);
        Ok(Self {
            surface,
            device,
            queue,
            config,
            quads,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        // A minimized window can be zero wide; a surface cannot.
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn draw(&mut self, background: Color, list: &DrawList) {
        let Some(frame) = self.next_frame() else {
            return;
        };
        self.quads
            .prepare(&self.device, &self.queue, list, &self.config);
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some(FRAME_LABEL),
            });
        // Beginning the pass clears the frame; dropping it ends the pass.
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(FRAME_LABEL),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(background.to_wgpu()),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            ..Default::default()
        });
        self.quads.draw(&mut pass);
        drop(pass);
        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }

    fn next_frame(&self) -> Option<wgpu::SurfaceTexture> {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => None,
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
