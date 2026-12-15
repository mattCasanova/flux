//! wgpu device, queue, and surface setup.
//!
//! This module handles GPU initialization. Everything here is
//! pub(crate) — no wgpu types leak outside flux-renderer.

use anyhow::{Context, Result};
use std::sync::Arc;

/// Holds all wgpu state — device, queue, surface, and config.
pub(crate) struct GpuContext {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The window's surface. `None` for a headless context, which
    /// only ever renders into an offscreen texture (frame capture).
    pub surface: Option<wgpu::Surface<'static>>,
    /// Size and format every pipeline and buffer is built against.
    /// For a headless context nothing is configured with it; it just
    /// carries the same facts.
    pub surface_config: wgpu::SurfaceConfiguration,
}

impl GpuContext {
    /// Initialize wgpu with a winit window.
    pub(crate) fn new(window: Arc<winit::window::Window>) -> Result<Self> {
        let size = window.inner_size();
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let surface = instance.create_surface(window)?;
        let adapter = Self::request_adapter(&instance, Some(&surface))?;
        log::info!(
            "Available surface formats: {:?}",
            surface.get_capabilities(&adapter).formats
        );
        let (device, queue) = Self::request_device(&adapter)?;
        let surface_config = Self::configure_surface(&surface, &adapter, &device, size)?;

        Ok(Self {
            device,
            queue,
            surface: Some(surface),
            surface_config,
        })
    }

    /// Initialize wgpu with no window: frames are drawn into an
    /// offscreen texture and read back (see `Renderer::capture`).
    /// Fails when the machine has no usable GPU adapter.
    pub(crate) fn headless(width: u32, height: u32) -> Result<Self> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = Self::request_adapter(&instance, None)?;
        let (device, queue) = Self::request_device(&adapter)?;
        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            // Non-sRGB for the same reason as the window surface.
            format: wgpu::TextureFormat::Rgba8Unorm,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        Ok(Self {
            device,
            queue,
            surface: None,
            surface_config,
        })
    }

    /// Resize the surface when the window size changes.
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.surface_config.width = width;
            self.surface_config.height = height;
            if let Some(surface) = &self.surface {
                surface.configure(&self.device, &self.surface_config);
            }
        }
    }

    /// Get the surface texture format.
    pub(crate) const fn format(&self) -> wgpu::TextureFormat {
        self.surface_config.format
    }

    fn request_adapter(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<wgpu::Adapter> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
        }))?;

        log::info!("GPU adapter: {}", adapter.get_info().name);

        Ok(adapter)
    }

    fn request_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue)> {
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("Flux GPU Device"),
                ..Default::default()
            }))?;

        Ok((device, queue))
    }

    /// Use non-sRGB format — our colors are already in sRGB space (hex from theme file).
    /// Using an sRGB format would double-gamma them, making colors appear washed out.
    fn configure_surface(
        surface: &wgpu::Surface<'_>,
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        size: winit::dpi::PhysicalSize<u32>,
    ) -> Result<wgpu::SurfaceConfiguration> {
        // Both lists are empty when the adapter cannot draw to the
        // surface at all.
        let surface_caps = surface.get_capabilities(adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| !f.is_srgb())
            .or_else(|| surface_caps.formats.first())
            .copied()
            .context("the GPU adapter offers no pixel format for the window's surface")?;
        let alpha_mode = surface_caps
            .alpha_modes
            .first()
            .copied()
            .context("the GPU adapter offers no alpha mode for the window's surface")?;

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(device, &config);

        log::info!("Selected surface format: {surface_format:?}");

        Ok(config)
    }
}
