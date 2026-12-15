//! One-time GPU resource creation helpers.
//!
//! These functions run during `Renderer::new` (and once per atlas rebuild
//! on DPI change). They never touch `self` — pure `fn`s that take a
//! `wgpu::Device` and return a resource. Isolating them here keeps
//! `renderer.rs` focused on lifecycle rather than GPU initialization.

use flux_types::num;
use wgpu::util::DeviceExt;

use super::pipeline::Uniforms;
use super::types::{CellInstance, QUAD_VERTICES};

pub(crate) fn create_quad_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Quad Vertex Buffer"),
        contents: bytemuck::cast_slice(QUAD_VERTICES),
        usage: wgpu::BufferUsages::VERTEX,
    })
}

pub(crate) fn create_uniform_buffer(
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
) -> wgpu::Buffer {
    let uniforms = Uniforms::ortho(
        num::f32_from_u32(config.width),
        num::f32_from_u32(config.height),
    );
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Uniform Buffer"),
        contents: bytemuck::cast_slice(&[uniforms]),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

pub(crate) fn create_instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    let size = num::u64_from_usize(capacity * size_of::<CellInstance>());
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Cell Instance Buffer"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(crate) fn create_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Atlas Sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}
