//! Frame rendering — `render()` and its private helpers.
//!
//! Owns the per-frame work that doesn't change with content: acquire a
//! surface texture, begin a render pass, clear, draw all instances in
//! one call, submit. Nothing here rebuilds the instance buffer — that
//! happens in the `set_*` methods via `rebuild_combined_buffer` in
//! `buffer.rs`.

use anyhow::{Context, Result};
use flux_types::num;

use crate::capture::Frame;
use crate::renderer::Renderer;

impl Renderer {
    /// Render a frame.
    ///
    /// # Errors
    ///
    /// If the surface will not give a texture to draw into. A
    /// timeout, a hidden window and no window at all are not errors:
    /// the frame is skipped.
    pub fn render(&mut self) -> Result<()> {
        let output = self.acquire_surface_texture()?;
        let Some(output) = output else { return Ok(()) };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Flux Render Encoder"),
            });

        self.render_pass(&mut encoder, &view);

        self.gpu.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }

    /// Draw the current frame into an offscreen texture and read the
    /// pixels back. Works with or without a window; nothing is
    /// presented. This is how tests and tools look at what Flux draws.
    ///
    /// # Errors
    ///
    /// If the frame is larger than the GPU's texture limit, if the
    /// surface format is neither RGBA8 nor BGRA8, or if reading the
    /// pixels back from the GPU fails.
    pub fn capture(&mut self) -> Result<Frame> {
        let width = self.gpu.surface_config.width;
        let height = self.gpu.surface_config.height;
        let format = self.gpu.surface_config.format;
        let limit = self.gpu.device.limits().max_texture_dimension_2d;
        anyhow::ensure!(
            width <= limit && height <= limit,
            "cannot capture a {width}x{height} frame: this GPU's limit is {limit}px per side"
        );
        let bgra = match format {
            wgpu::TextureFormat::Rgba8Unorm => false,
            wgpu::TextureFormat::Bgra8Unorm => true,
            other => anyhow::bail!("cannot capture a {other:?} frame"),
        };

        let texture = self.capture_target();
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Rows in the readback buffer are padded to wgpu's alignment.
        let row_bytes = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_row_bytes = row_bytes.div_ceil(align) * align;
        let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Flux Capture Readback"),
            size: u64::from(padded_row_bytes) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Flux Capture Encoder"),
            });
        self.render_pass(&mut encoder, &view);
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
                    bytes_per_row: Some(padded_row_bytes),
                    rows_per_image: Some(height),
                },
            },
            texture.size(),
        );
        self.gpu.queue.submit(std::iter::once(encoder.finish()));

        let mut rgba = self.read_back(&buffer, row_bytes, padded_row_bytes)?;
        if bgra {
            for pixel in rgba.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
        }

        Ok(Frame {
            width,
            height,
            rgba,
        })
    }

    /// A texture the size and format of the surface, to draw a frame
    /// into and copy it out of.
    fn capture_target(&self) -> wgpu::Texture {
        self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Flux Capture Target"),
            size: wgpu::Extent3d {
                width: self.gpu.surface_config.width,
                height: self.gpu.surface_config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.gpu.surface_config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    /// Wait for the frame copied into `buffer` and take its pixels
    /// out, row by row. A row holds `row_bytes` of pixels and takes
    /// `padded_row_bytes` in the buffer: the padding is left behind.
    fn read_back(
        &self,
        buffer: &wgpu::Buffer,
        row_bytes: u32,
        padded_row_bytes: u32,
    ) -> Result<Vec<u8>> {
        let (tx, rx) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                // The receiver only goes away if capture() already bailed.
                if tx.send(result).is_err() {
                    log::warn!("capture readback finished after the capture gave up");
                }
            });
        self.gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| anyhow::anyhow!("GPU poll failed during capture: {e:?}"))?;
        rx.recv()
            .map_err(|e| anyhow::anyhow!("capture readback never completed: {e}"))?
            .map_err(|e| anyhow::anyhow!("capture readback failed: {e:?}"))?;

        let row_len = num::usize_from_u32(row_bytes);
        let rows = num::usize_from_u32(self.gpu.surface_config.height);
        let mut rgba = Vec::with_capacity(row_len * rows);
        {
            let mapped = buffer.slice(..).get_mapped_range();
            for row in mapped.chunks(num::usize_from_u32(padded_row_bytes)) {
                let pixels = row.get(..row_len).with_context(|| {
                    format!(
                        "capture readback is short: a row of {} bytes where {row_len} were expected",
                        row.len()
                    )
                })?;
                rgba.extend_from_slice(pixels);
            }
        }
        buffer.unmap();
        Ok(rgba)
    }

    /// Acquire the next surface texture. Returns None if the frame
    /// should be skipped — always the case without a window.
    fn acquire_surface_texture(&self) -> Result<Option<wgpu::SurfaceTexture>> {
        let Some(surface) = &self.gpu.surface else {
            return Ok(None);
        };
        match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => Ok(Some(texture)),
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                Ok(None)
            }
            other => Err(anyhow::anyhow!("Surface texture error: {other:?}")),
        }
    }

    /// Execute the render pass — clear screen and draw glyphs.
    fn render_pass(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Main Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(self.wgpu_clear_color()),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        self.draw_glyphs(&mut pass);
    }

    /// Draw all glyph instances in a single draw call.
    fn draw_glyphs<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if self.instance_count == 0 {
            return;
        }

        pass.set_pipeline(&self.drawing.pipeline);
        pass.set_bind_group(0, &self.drawing.bind_group, &[]);
        pass.set_vertex_buffer(0, self.drawing.quad_vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        pass.draw(0..4, 0..self.instance_count);
    }

    /// Convert our Color to `wgpu::Color`. Uses the effective clear so
    /// raw-mode alt-screen programs fill the whole window with their bg,
    /// not just the cells they happen to cover.
    fn wgpu_clear_color(&self) -> wgpu::Color {
        wgpu::Color {
            r: f64::from(self.effective_clear_color.r),
            g: f64::from(self.effective_clear_color.g),
            b: f64::from(self.effective_clear_color.b),
            a: f64::from(self.effective_clear_color.a),
        }
    }
}
