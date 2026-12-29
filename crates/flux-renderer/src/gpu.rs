use crate::constants::{DEVICE_LABEL, POWER_PREFERENCE, WRITTEN_IN_PLACE};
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
        required_features: asked_of(&adapter),
        ..Default::default()
    }))
    .map_err(|error| RenderError::Device(error.into()))?;
    Ok((adapter, device, queue))
}

// Where the GPU's memory is the machine's own, as on every Mac with
// Apple's chips, a frame's rects are written where the GPU reads
// them, with no copy between (`quads.rs`), and wgpu must be asked for
// that. Where the GPU has memory of its own the same costs time
// (wgpu's word on this feature), so there it is not asked for.
fn asked_of(adapter: &wgpu::Adapter) -> wgpu::Features {
    if adapter.get_info().device_type == wgpu::DeviceType::IntegratedGpu {
        adapter.features() & WRITTEN_IN_PLACE
    } else {
        wgpu::Features::empty()
    }
}
