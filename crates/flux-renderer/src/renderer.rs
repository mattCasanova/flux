use std::cell::RefCell;

use flux_math::{PixelSize, Scale};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::atlas::Atlas;
use crate::capture;
use crate::cell::Cells;
use flux_color::Color;
use flux_drawlist::DrawList;
use flux_font::{CellPixels, CellSize, Families, Font, Measure, TerminalFace, Weight};

use crate::color::wgpu_color;
use crate::constants::FRAME_LABEL;
use crate::error::RenderError;
use crate::frame::Frame;
use crate::glyphs::Glyphs;
use crate::gpu;
use crate::icons::Icons;
use crate::kept::{Kept, MadeFor};
use crate::quads::{Quads, Written};
use crate::surface;
use crate::to_quads::ToQuads;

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
    cells: Cells,
    icons: Icons,
    quads: Quads,
    // What the last list drawn was made into, a run at a time.
    kept: Kept<Option<Written>>,
}

impl Renderer {
    pub fn new<W>(
        window: W,
        size: PixelSize,
        scale: Scale,
        terminal: TerminalFace<'_>,
    ) -> Result<Self, RenderError>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        let instance = gpu::instance();
        let surface = instance
            .create_surface(window)
            .map_err(|error| RenderError::Surface(error.into()))?;
        let (adapter, device, queue) = gpu::open(&instance, Some(&surface))?;
        let config = surface::config(&surface, &adapter, size.width, size.height)?;
        surface.configure(&device, &config);
        Ok(Self::assemble(
            Some(surface),
            (device, queue),
            config,
            scale,
            terminal,
        ))
    }

    // No window: for tests and tools, which draw with `capture`.
    pub fn headless(
        size: PixelSize,
        scale: Scale,
        terminal: TerminalFace<'_>,
    ) -> Result<Self, RenderError> {
        let instance = gpu::instance();
        let (_, device, queue) = gpu::open(&instance, None)?;
        let config = surface::offscreen_config(size.width, size.height);
        Ok(Self::assemble(
            None,
            (device, queue),
            config,
            scale,
            terminal,
        ))
    }

    fn assemble(
        surface: Option<wgpu::Surface<'static>>,
        (device, queue): (wgpu::Device, wgpu::Queue),
        config: wgpu::SurfaceConfiguration,
        scale: Scale,
        terminal: TerminalFace<'_>,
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
            glyphs: RefCell::new(Glyphs::new(terminal)),
            cells: Cells::default(),
            icons: Icons::default(),
            quads,
            kept: Kept::new(),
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

    // The settings changed while Flux runs. True where the terminal's
    // text is drawn another way from now on: its cell is measured again.
    // A face is not in a draw list's items, so nothing kept of the last
    // list stands, whatever the answer: and so for the two after this.
    pub fn set_terminal_face(&mut self, terminal: TerminalFace<'_>) -> bool {
        self.kept.forget();
        let changed = self.glyphs.get_mut().set_terminal(terminal);
        if changed {
            self.cells = Cells::default();
        }
        changed
    }

    // The family of Flux's own screens, as the settings name it: none is
    // the system's own, and so is one that is not installed. True where
    // their text is another width from now on.
    pub fn set_interface_family(&mut self, family: &str) -> bool {
        self.kept.forget();
        self.glyphs.get_mut().set_interface(family)
    }

    // The families installed, for whoever offers them to pick from.
    #[must_use]
    pub fn families(&self) -> Families {
        self.glyphs.borrow().families()
    }

    // How heavy the plain words of Flux's own screens are, in either face,
    // as the settings say: a word that stands out among them is drawn a
    // step heavier. The terminal's cells are as heavy as each says. True
    // where the words are another width from now on.
    pub fn set_interface_weight(&mut self, weight: Weight) -> bool {
        self.kept.forget();
        self.glyphs.get_mut().set_words_weight(weight)
    }

    // False where there was no frame to draw into: nothing was shown.
    pub fn draw(&mut self, background: Color, list: DrawList) -> bool {
        let Some(frame) = self.next_frame() else {
            return false;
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
        // The moment a frame leaves Flux for the screen: what
        // `scripts/perf-typing.sh` times a key to.
        log::trace!("a frame presented");
        true
    }

    // Draws exactly what `draw` would, into a texture that is read back
    // instead of shown.
    pub fn capture(&mut self, background: Color, list: &DrawList) -> Result<Frame, RenderError> {
        self.prepare(list.clone());
        capture::capture(&self.device, &self.queue, &self.config, |encoder, view| {
            self.render(encoder, view, background);
        })
    }

    // Only the runs of the list that are not what they were are made
    // into quads and written again (`kept.rs`).
    fn prepare(&mut self, list: DrawList) {
        let made_for = MadeFor {
            scale: self.scale,
            width: self.config.width,
            height: self.config.height,
        };
        let mut to_quads = ToQuads {
            atlas: &mut self.atlas,
            glyphs: self.glyphs.get_mut(),
            cells: &self.cells,
            icons: &mut self.icons,
            queue: &self.queue,
            scale: self.scale,
        };
        let (quads, gpu, config) = (&self.quads, (&self.device, &self.queue), &self.config);
        self.kept.take(list, made_for, |run, before| {
            let made = to_quads.of(run.items.iter().zip(run.clips.iter().copied()));
            quads.written(gpu, &made, config, before.flatten())
        });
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
        self.quads.draw(&mut pass, self.kept.made().flatten());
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

impl Measure for Renderer {
    fn width(&self, content: &str, font: Font) -> f32 {
        let pixels = self.glyphs.borrow_mut().width(content, font, self.scale);
        self.scale.points(pixels)
    }

    fn cell(&self, size: f32) -> CellSize {
        self.cells
            .of(&mut self.glyphs.borrow_mut(), size, self.scale)
    }
}

// The number a grid of cells is drawn with (`cell_grid.rs` asks the
// same `Cells`), so what a shell's program is told a cell is and
// what is on screen cannot differ.
impl CellPixels for Renderer {
    fn cell_pixels(&self, size: f32) -> PixelSize {
        self.cells
            .pixels(&mut self.glyphs.borrow_mut(), size, self.scale)
    }
}
