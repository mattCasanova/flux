use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::atlas::Atlas;
use crate::capture;
use crate::color::Color;
use crate::constants::{DEVICE_LABEL, FRAME_LABEL, POWER_PREFERENCE};
use crate::draw_list::{DrawList, Item, Rect, Text};
use crate::error::RenderError;
use crate::frame::Frame;
use crate::glyphs::{Glyph, Glyphs};
use crate::icons::{Icon, Icons};
use crate::num::{f32_from_i32, f32_from_u32, whole_pixels};
use crate::quads::{Quad, Quads};
use crate::surface;

#[derive(Debug)]
pub struct Renderer {
    // None for a headless renderer, which draws only through `capture`.
    surface: Option<wgpu::Surface<'static>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    atlas: Atlas,
    glyphs: Glyphs,
    icons: Icons,
    quads: Quads,
}

impl Renderer {
    pub fn new<W>(window: W, width: u32, height: u32) -> Result<Self, RenderError>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        let instance = instance();
        let surface = instance
            .create_surface(window)
            .map_err(|error| RenderError::Surface(error.into()))?;
        let (adapter, device, queue) = open_gpu(&instance, Some(&surface))?;
        let config = surface::config(&surface, &adapter, width, height)?;
        surface.configure(&device, &config);
        Ok(Self::assemble(Some(surface), device, queue, config))
    }

    // No window: for tests and tools, which draw with `capture`.
    pub fn headless(width: u32, height: u32) -> Result<Self, RenderError> {
        let instance = instance();
        let (_, device, queue) = open_gpu(&instance, None)?;
        let config = surface::offscreen_config(width, height);
        Ok(Self::assemble(None, device, queue, config))
    }

    fn assemble(
        surface: Option<wgpu::Surface<'static>>,
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: wgpu::SurfaceConfiguration,
    ) -> Self {
        let atlas = Atlas::new(&device, &queue);
        let quads = Quads::new(&device, config.format, atlas.view());
        Self {
            surface,
            device,
            queue,
            config,
            atlas,
            glyphs: Glyphs::new(),
            icons: Icons::default(),
            quads,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        // A minimized window can be zero wide; a surface cannot.
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
    }

    pub fn draw(&mut self, background: Color, list: &DrawList) {
        let Some(frame) = self.next_frame() else {
            return;
        };
        self.prepare(list);
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some(FRAME_LABEL),
            });
        self.render(&mut encoder, &view, background);
        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }

    // Draws exactly what `draw` would, into a texture that is read back
    // instead of shown.
    pub fn capture(&mut self, background: Color, list: &DrawList) -> Result<Frame, RenderError> {
        self.prepare(list);
        capture::capture(&self.device, &self.queue, &self.config, |encoder, view| {
            self.render(encoder, view, background);
        })
    }

    fn prepare(&mut self, list: &DrawList) {
        let mut quads = Vec::with_capacity(list.items().len());
        for item in list.items() {
            match item {
                Item::Rect { rect, color } => quads.push(Quad {
                    rect: *rect,
                    uv: self.atlas.white(),
                    color: *color,
                    own_colors: false,
                }),
                Item::Text(text) => {
                    let line =
                        self.glyphs
                            .line(&mut self.atlas, &self.queue, &text.content, text.font);
                    quads.extend(line.into_iter().map(|glyph| glyph_quad(text, glyph)));
                }
                Item::Icon { icon, rect, color } => {
                    quads.extend(self.icon_quad(*icon, *rect, *color));
                }
            }
        }
        self.quads
            .prepare(&self.device, &self.queue, &quads, &self.config);
    }

    fn icon_quad(&mut self, icon: Icon, rect: Rect, color: Color) -> Option<Quad> {
        let square = square_in(rect);
        let side = whole_pixels(square.width);
        let uv = self.icons.get(&mut self.atlas, &self.queue, icon, side)?;
        Some(Quad {
            rect: Rect::new(
                square.x.round(),
                square.y.round(),
                f32_from_u32(side),
                f32_from_u32(side),
            ),
            uv,
            color,
            own_colors: false,
        })
    }

    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        background: Color,
    ) {
        // Beginning the pass clears the frame; dropping it ends the pass.
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(FRAME_LABEL),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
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
    }

    fn next_frame(&self) -> Option<wgpu::SurfaceTexture> {
        let Some(surface) = &self.surface else {
            log::error!("draw called on a renderer with no window: use capture");
            return None;
        };
        match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
            other @ (wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded) => {
                log::debug!("no frame to draw into this time: {other:?}");
                None
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                log::info!("the window's surface was out of date: set up again");
                surface.configure(&self.device, &self.config);
                None
            }
            other => {
                log::error!("no frame to draw into: {other:?}");
                None
            }
        }
    }
}

// On whole pixels, as the glyph was rasterized: between two, the
// nearest-pixel sampling would drop or double a column.
fn glyph_quad(text: &Text, glyph: Glyph) -> Quad {
    let x = text.x.round() + f32_from_i32(glyph.x);
    let y = text.y.round() + f32_from_i32(glyph.y);
    Quad {
        rect: Rect::new(x, y, f32_from_u32(glyph.width), f32_from_u32(glyph.height)),
        uv: glyph.uv,
        color: text.color,
        own_colors: glyph.own_colors,
    }
}

fn square_in(rect: Rect) -> Rect {
    let side = rect.width.min(rect.height).max(0.0);
    Rect::new(
        rect.x + (rect.width - side) / 2.0,
        rect.y + (rect.height - side) / 2.0,
        side,
        side,
    )
}

fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env())
}

fn open_gpu(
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

#[cfg(test)]
mod tests {
    use super::square_in;
    use crate::draw_list::Rect;

    #[test]
    fn an_icon_fills_the_largest_square_in_the_middle_of_its_rect() {
        let wide = Rect::new(10.0, 20.0, 40.0, 16.0);
        assert_eq!(square_in(wide), Rect::new(22.0, 20.0, 16.0, 16.0));
        let tall = Rect::new(0.0, 0.0, 16.0, 40.0);
        assert_eq!(square_in(tall), Rect::new(0.0, 12.0, 16.0, 16.0));
    }

    #[test]
    fn a_rect_with_no_size_holds_no_icon() {
        let flat = Rect::new(5.0, 5.0, -3.0, 10.0);
        assert_eq!(square_in(flat).width, 0.0);
    }
}
