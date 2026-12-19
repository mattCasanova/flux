use std::sync::mpsc;

use crate::constants::CAPTURE_LABEL;
use crate::error::RenderError;
use crate::frame::Frame;
use flux_math::num::usize_from_u32;

pub(crate) fn capture<R>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    config: &wgpu::SurfaceConfiguration,
    render: R,
) -> Result<Frame, RenderError>
where
    R: FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView),
{
    let (width, height) = (config.width, config.height);
    let limit = device.limits().max_texture_dimension_2d;
    if width > limit || height > limit {
        return Err(RenderError::CaptureSize {
            width,
            height,
            limit,
        });
    }
    let swap_red_and_blue = match config.format {
        wgpu::TextureFormat::Rgba8Unorm => false,
        wgpu::TextureFormat::Bgra8Unorm => true,
        other => return Err(RenderError::CaptureFormat(format!("{other:?}"))),
    };
    let texture = target(device, config);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let row_bytes = width * 4;
    let padded = padded_row_bytes(row_bytes);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(CAPTURE_LABEL),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some(CAPTURE_LABEL),
    });
    render(&mut encoder, &view);
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    queue.submit(std::iter::once(encoder.finish()));
    let padded_rows = read_back(device, &buffer)?;
    let mut rgba = unpad_rows(&padded_rows, row_bytes, padded).ok_or_else(|| {
        RenderError::Readback("a row came back shorter than the frame is wide".into())
    })?;
    if swap_red_and_blue {
        swap_red_blue(&mut rgba);
    }
    Frame::new(width, height, rgba)
}

fn target(device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(CAPTURE_LABEL),
        size: wgpu::Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: config.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn read_back(device: &wgpu::Device, buffer: &wgpu::Buffer) -> Result<Vec<u8>, RenderError> {
    let (sender, receiver) = mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |mapped| {
            // The receiver is gone only if the capture already failed.
            if sender.send(mapped).is_err() {
                log::warn!("a capture's pixels came back after it gave up");
            }
        });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| RenderError::Readback(error.into()))?;
    receiver
        .recv()
        .map_err(|error| RenderError::Readback(error.into()))?
        .map_err(|error| RenderError::Readback(error.into()))?;
    let bytes = buffer.slice(..).get_mapped_range().to_vec();
    buffer.unmap();
    Ok(bytes)
}

// A copy out of a texture pads each row to wgpu's alignment.
const fn padded_row_bytes(row_bytes: u32) -> u32 {
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    row_bytes.div_ceil(align) * align
}

fn unpad_rows(padded_rows: &[u8], row_bytes: u32, padded: u32) -> Option<Vec<u8>> {
    let row_len = usize_from_u32(row_bytes);
    let mut rgba = Vec::with_capacity(padded_rows.len());
    for row in padded_rows.chunks(usize_from_u32(padded)) {
        rgba.extend_from_slice(row.get(..row_len)?);
    }
    Some(rgba)
}

fn swap_red_blue(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
}

#[cfg(test)]
mod tests {
    use super::{padded_row_bytes, swap_red_blue, unpad_rows};

    #[test]
    fn a_row_is_padded_to_256_bytes() {
        assert_eq!(padded_row_bytes(40), 256);
        assert_eq!(padded_row_bytes(256), 256);
        assert_eq!(padded_row_bytes(260), 512);
    }

    #[test]
    fn the_padding_is_left_behind() {
        let padded = [1, 2, 0, 0, 3, 4, 0, 0];
        assert_eq!(unpad_rows(&padded, 2, 4), Some(vec![1, 2, 3, 4]));
    }

    #[test]
    fn a_short_row_is_refused() {
        assert_eq!(unpad_rows(&[1, 2, 0, 0, 3], 2, 4), None);
    }

    #[test]
    fn blue_first_pixels_become_red_first() {
        let mut pixels = [10, 20, 30, 255, 1, 2, 3, 4];
        swap_red_blue(&mut pixels);
        assert_eq!(pixels, [30, 20, 10, 255, 3, 2, 1, 4]);
    }
}
