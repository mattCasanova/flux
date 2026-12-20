use std::cell::RefCell;

use flux_math::num::{f32_from_i32, f32_from_u32, whole_pixels};
use flux_math::{PixelSize, Rect, Scale};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::atlas::Atlas;
use crate::capture;
use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Item};
use flux_font::{Font, Measure};

use crate::color::wgpu_color;
use crate::constants::{DEVICE_LABEL, FRAME_LABEL, POWER_PREFERENCE};
use crate::error::RenderError;
use crate::frame::Frame;
use crate::glyphs::{Glyph, Glyphs};
use crate::icons::Icons;
use crate::quads::{PixelRect, Quad, Quads, Shape};
use crate::surface;

#[derive(Debug)]
pub struct Renderer {
    // None for a headless renderer, which draws only through `capture`.
    surface: Option<wgpu::Surface<'static>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    // The draw list is in points; this turns them into pixels.
    scale: Scale,
    // From a resize until `end_resize`, a frame goes up in the same
    // step as the window's new size (`metal.rs`; a Mac's need alone).
    in_step_with_window: bool,
    atlas: Atlas,
    // Shaping changes the font system's caches, and views measure
    // text through a shared `&Renderer` while they lay out, so it is
    // borrowed for the length of one shaping and never across a call.
    glyphs: RefCell<Glyphs>,
    icons: Icons,
    quads: Quads,
}

impl Renderer {
    pub fn new<W>(window: W, size: PixelSize, scale: Scale) -> Result<Self, RenderError>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        let instance = instance();
        let surface = instance
            .create_surface(window)
            .map_err(|error| RenderError::Surface(error.into()))?;
        let (adapter, device, queue) = open_gpu(&instance, Some(&surface))?;
        let config = surface::config(&surface, &adapter, size.width, size.height)?;
        surface.configure(&device, &config);
        Ok(Self::assemble(Some(surface), device, queue, config, scale))
    }

    // No window: for tests and tools, which draw with `capture`.
    pub fn headless(size: PixelSize, scale: Scale) -> Result<Self, RenderError> {
        let instance = instance();
        let (_, device, queue) = open_gpu(&instance, None)?;
        let config = surface::offscreen_config(size.width, size.height);
        Ok(Self::assemble(None, device, queue, config, scale))
    }

    fn assemble(
        surface: Option<wgpu::Surface<'static>>,
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: wgpu::SurfaceConfiguration,
        scale: Scale,
    ) -> Self {
        let atlas = Atlas::new(&device, &queue);
        let quads = Quads::new(&device, config.format, atlas.view());
        Self {
            surface,
            device,
            queue,
            config,
            scale,
            in_step_with_window: false,
            atlas,
            glyphs: RefCell::new(Glyphs::new()),
            icons: Icons::default(),
            quads,
        }
    }

    pub fn resize(&mut self, size: PixelSize) {
        // A minimized window can be zero wide; a surface cannot.
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
        self.present_in_step(true);
    }

    // The window has stopped changing size: frames go up as soon as
    // they are drawn again, and wait for nothing.
    pub fn end_resize(&mut self) {
        self.present_in_step(false);
    }

    fn present_in_step(&mut self, on: bool) {
        if self.in_step_with_window == on {
            return;
        }
        self.in_step_with_window = on;
        log::debug!("frames go up in step with the window's size: {on}");
        #[cfg(target_os = "macos")]
        if let Some(surface) = &self.surface {
            crate::metal::present_with_the_window(surface, on);
        }
    }

    // The window moved to a screen with another scale: from the next
    // draw, text and icons are drawn afresh at the new size.
    pub const fn set_scale(&mut self, scale: Scale) {
        self.scale = scale;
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
                Item::Rect {
                    rect,
                    color,
                    radius,
                    outline,
                } => quads.push(Quad {
                    area: PixelRect::from_points(*rect, self.scale),
                    uv: self.atlas.white(),
                    color: *color,
                    own_colors: false,
                    shape: Shape::from_points(*radius, *outline, self.scale),
                }),
                Item::Text(text) => {
                    let line =
                        self.glyphs
                            .get_mut()
                            .line(&mut self.atlas, &self.queue, text, self.scale);
                    let left = whole_pixel(text.origin.x, self.scale);
                    let top = whole_pixel(text.origin.y, self.scale);
                    quads.extend(
                        line.into_iter()
                            .map(|glyph| glyph_quad((left, top), glyph, text.color)),
                    );
                }
                Item::Icon { icon, rect, color } => {
                    quads.extend(self.icon_quad(*icon, *rect, *color));
                }
            }
        }
        self.quads
            .prepare(&self.device, &self.queue, &quads, &self.config);
    }

    // The corner and the side each on whole pixels, apart, so the icon
    // stays square wherever its corner lands.
    fn icon_quad(&mut self, icon: Icon, rect: Rect, color: Color) -> Option<Quad> {
        let square = square_in(rect);
        let side = whole_pixels(self.scale.pixels(square.size.width));
        let uv = self.icons.get(&mut self.atlas, &self.queue, icon, side)?;
        let left = whole_pixel(square.origin.x, self.scale);
        let top = whole_pixel(square.origin.y, self.scale);
        Some(Quad {
            area: PixelRect {
                left,
                top,
                right: left + f32_from_u32(side),
                bottom: top + f32_from_u32(side),
            },
            uv,
            color,
            own_colors: false,
            shape: Shape::SQUARE,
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
                    load: wgpu::LoadOp::Clear(wgpu_color(background)),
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

// Text and icons go on whole pixels, as they were rasterized: between
// two, the nearest-pixel sampling would drop or double a column.
impl Measure for Renderer {
    fn width(&self, content: &str, font: Font) -> f32 {
        let pixels = self.glyphs.borrow_mut().width(
            content,
            font.face,
            font.weight,
            self.scale.pixels(font.size),
        );
        self.scale.points(pixels)
    }
}

const fn whole_pixel(points: f32, scale: Scale) -> f32 {
    scale.pixels(points).round()
}

fn glyph_quad((left, top): (f32, f32), glyph: Glyph, color: Color) -> Quad {
    let left = left + f32_from_i32(glyph.x);
    let top = top + f32_from_i32(glyph.y);
    Quad {
        area: PixelRect {
            left,
            top,
            right: left + f32_from_u32(glyph.width),
            bottom: top + f32_from_u32(glyph.height),
        },
        uv: glyph.uv,
        color,
        own_colors: glyph.own_colors,
        shape: Shape::SQUARE,
    }
}

fn square_in(rect: Rect) -> Rect {
    let Rect { origin, size } = rect;
    let side = size.width.min(size.height).max(0.0);
    Rect::new(
        origin.x + (size.width - side) / 2.0,
        origin.y + (size.height - side) / 2.0,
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
    use flux_math::{Rect, Scale};

    use super::{square_in, whole_pixel};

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
        assert_eq!(square_in(flat).size.width, 0.0);
    }

    #[test]
    fn half_a_point_on_retina_is_a_whole_pixel() {
        assert_eq!(whole_pixel(10.5, Scale(2.0)), 21.0);
        assert_eq!(whole_pixel(10.3, Scale(1.0)), 10.0);
    }
}
