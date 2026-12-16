//! Atlas texture allocation and clearing — wgpu-specific GPU resource
//! setup that isolates the atlas size constant and the texture format
//! from the rasterization logic.
//!
//! The texture holds four bytes a pixel, so that a color glyph (an
//! emoji) fits beside the others. A glyph of one channel is kept as
//! white with its coverage as alpha; a color glyph as its own red,
//! green and blue, each multiplied by its alpha, and that alpha
//! (`pixels.rs` says why).

use flux_types::num;

pub(crate) const ATLAS_SIZE: u32 = 2048;

/// Bytes in one pixel of the atlas: red, green, blue, alpha.
pub(crate) const BYTES_PER_PIXEL: u32 = 4;

pub(crate) fn create_atlas_texture(device: &wgpu::Device) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Glyph Atlas"),
        size: wgpu::Extent3d {
            width: ATLAS_SIZE,
            height: ATLAS_SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

pub(crate) fn clear_atlas_texture(queue: &wgpu::Queue, texture: &wgpu::Texture) {
    let zeros = vec![0u8; num::usize_from_u32(ATLAS_SIZE * ATLAS_SIZE * BYTES_PER_PIXEL)];
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &zeros,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(ATLAS_SIZE * BYTES_PER_PIXEL),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: ATLAS_SIZE,
            height: ATLAS_SIZE,
            depth_or_array_layers: 1,
        },
    );
}
