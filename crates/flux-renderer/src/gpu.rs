use crate::constants::{DEVICE_LABEL, POWER_PREFERENCE};
use crate::error::RenderError;

pub(crate) fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env())
}

pub(crate) fn open(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), RenderError> {
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: POWER_PREFERENCE,
        compatible_surface: surface,
        force_fallback_adapter: false,
    }))
    .map_err(|error| RenderError::Adapter(error.into()))?;
    log::info!("GPU: {}", adapter.get_info().name);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some(DEVICE_LABEL),
        ..Default::default()
    }))
    .map_err(|error| RenderError::Device(error.into()))?;
    Ok((adapter, device, queue))
}
