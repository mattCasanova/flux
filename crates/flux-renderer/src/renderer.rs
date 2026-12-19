//! Renderer struct + lifecycle (new, resize, config setters, font rebuild).
//!
//! This module owns the struct definition and the methods that aren't
//! tied to a specific rendering pass: construction, configuration,
//! resize, font rebuild, metrics. The actual drawing lives in
//! `output.rs` / `input_chrome.rs` / `render_pass.rs` and hangs off
//! additional `impl Renderer` blocks there.
//!
//! All struct fields are `pub(crate)` so sibling modules can read and
//! mutate them directly — the alternative would be dozens of getter
//! methods and a flood of `mem::take` tricks. Since this is a single
//! crate, `pub(crate)` is the right visibility.

pub(crate) mod frames;
mod look;
pub(crate) mod panes;
mod tree;

pub use frames::{FrameHit, FrameSide};

use std::sync::Arc;

use anyhow::Result;

use crate::atlas::{self, GlyphStyle, TerminalFont};
use crate::core::{
    CellInstance, GpuContext, INITIAL_MAX_CELLS, Uniforms, create_bind_group,
    create_bind_group_layout, create_cell_pipeline, create_instance_buffer, create_quad_buffer,
    create_sampler, create_uniform_buffer,
};
use flux_types::{Color, num};

/// Cell dimensions in pixels.
#[derive(Debug, Clone, Copy)]
pub struct CellMetrics {
    /// Width of one cell, in pixels.
    pub width: f32,
    /// Height of one cell (one text row), in pixels.
    pub height: f32,
    /// Distance from a cell's top down to the glyph baseline, in pixels.
    pub baseline_offset: f32,
}

/// How the padding / clear color behaves while an alt-screen program
/// owns the grid.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum AltBgPolicy {
    /// Adopt the program's background (majority vote over the grid
    /// perimeter) so vim et al fill the window edge-to-edge.
    Sync,
    /// Keep the user's theme background.
    Theme,
    /// Always use this fixed color.
    Fixed(Color),
}

/// The shape of the text cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorStyle {
    /// A block over the whole cell, the character in it inverted.
    #[default]
    Block,
    /// A bar under the character.
    Underline,
}

/// What every frame's cells are drawn with on the GPU. Made once,
/// when the renderer is.
pub(crate) struct CellDrawing {
    pub(crate) pipeline: wgpu::RenderPipeline,
    pub(crate) bind_group: wgpu::BindGroup,
    pub(crate) quad_vertex_buffer: wgpu::Buffer,
    pub(crate) uniform_buffer: wgpu::Buffer,
}

impl CellDrawing {
    /// The glyph atlas for `font`, and what cells are drawn with on
    /// it, made on `gpu`.
    fn with_atlas(gpu: &GpuContext, font: TerminalFont<'_>) -> Result<(atlas::GlyphAtlas, Self)> {
        let atlas = atlas::GlyphAtlas::new(&gpu.device, &gpu.queue, font)?;
        let drawing = Self::new(gpu, &atlas);
        Ok((atlas, drawing))
    }

    fn new(gpu: &GpuContext, atlas: &atlas::GlyphAtlas) -> Self {
        let quad_vertex_buffer = create_quad_buffer(&gpu.device);
        let uniform_buffer = create_uniform_buffer(&gpu.device, &gpu.surface_config);
        let sampler = create_sampler(&gpu.device);
        let bind_group_layout = create_bind_group_layout(&gpu.device);
        let pipeline = create_cell_pipeline(&gpu.device, gpu.format(), &bind_group_layout);
        let bind_group = create_bind_group(
            &gpu.device,
            &bind_group_layout,
            &uniform_buffer,
            &atlas.texture_view,
            &sampler,
        );
        Self {
            pipeline,
            bind_group,
            quad_vertex_buffer,
            uniform_buffer,
        }
    }
}

/// The renderer — owns all GPU state and renders frames.
pub struct Renderer {
    pub(crate) gpu: GpuContext,
    pub(crate) atlas: atlas::GlyphAtlas,
    pub(crate) drawing: CellDrawing,
    pub(crate) clear_color: Color,
    /// The effective clear color used by the next render pass. Normally
    /// equals `clear_color`, but in raw mode we sync it to the alt-screen
    /// program's Normal bg so the sub-cell leftover space on the right and
    /// bottom edges of the grid (from integer cell math) doesn't leak the
    /// Flux theme color through vim's colorscheme.
    pub(crate) effective_clear_color: Color,
    /// Pre-allocated instance buffer — written to, never recreated during normal use.
    pub(crate) instance_buffer: wgpu::Buffer,
    pub(crate) instance_capacity: usize,
    /// A list painted before the sidebar has changed and not yet been
    /// sent to the GPU: the next upload must send everything.
    pub(crate) lists_unsent: bool,
    /// How many cells the lists painted before the sidebar held when
    /// they were last sent: checked, in debug builds, before a
    /// sidebar-only upload trusts them.
    pub(crate) sent_before_sidebar: usize,
    pub(crate) instance_count: u32,
    /// Per-pane output instances — rebuilt on `set_pane_grid`.
    pub(crate) pane_instances: std::collections::HashMap<u64, Vec<CellInstance>>,
    /// Where each pane's grid sits, and the empty band in its rows.
    pub(crate) pane_gaps: panes::Places,
    /// Per-pane scrollbar instances.
    pub(crate) pane_scrollbars: std::collections::HashMap<u64, Vec<CellInstance>>,
    /// The changes column of each surface that shows one, by the
    /// surface's id: its cells and what on it can be pressed. Painted
    /// in the order of the ids, over the panes and under their frames.
    pub(crate) changes: crate::ui::changes::Columns,
    /// Split dividers and the focused pane's border, rebuilt by
    /// `set_pane_frames`.
    pub(crate) frames: frames::Place,
    /// The footer strip along the foot of a tab: its cells and its
    /// chips. Painted over the frames.
    pub(crate) footer: crate::ui::footer::Footer,
    /// The history panel above an input bar: its cells, where it
    /// sits, and what it was drawn from.
    pub(crate) history: crate::ui::history::Place,
    /// The card beside a sidebar entry: its cells, where it sits,
    /// and what it was drawn from.
    pub(crate) card: crate::ui::card::Place,
    /// Transient one-line notice (top-center), e.g. close confirmation.
    pub(crate) notice_instances: Vec<CellInstance>,
    /// The notice last drawn, and the box it sits in.
    pub(crate) notice_book: crate::ui::notice::Book,
    /// Left edge and width, in pixels, of the strip a notice is
    /// centered in: the window less the sidebar. Set by the app's
    /// layout.
    pub(crate) notice_area: (f32, f32),
    /// The modal overlay panel (cheat sheet, command palette) and its
    /// dimmed backdrop. Drawn last, over everything.
    pub(crate) overlay_instances: Vec<CellInstance>,
    /// Where the palette last sat, and what it was drawn from.
    pub(crate) overlay_book: crate::ui::overlay::Book,
    /// A dialog that asks a question, drawn over the overlay's place,
    /// and where it and its buttons are.
    pub(crate) dialog_instances: Vec<CellInstance>,
    pub(crate) dialog: crate::ui::dialog::DialogPlace,
    /// Instances last sent for the settings page.
    pub(crate) page_instances: Vec<CellInstance>,
    /// Where the page last sat, and what it was drawn from. Cleared
    /// once the page is taken down, or its glyphs have gone stale.
    pub(crate) page_book: crate::ui::page::Book,
    /// Custom titlebar strip + its buttons.
    pub(crate) titlebar_instances: Vec<CellInstance>,
    /// The title bar last drawn, and where its panel button is.
    pub(crate) titlebar_toggle: crate::ui::titlebar::Place,
    /// Every pane's input bar: its cells, and where each bar sits.
    pub(crate) input_bars: crate::ui::input_bar::Bars,
    /// The autocomplete popup or the search bar (never both). Paint
    /// order is in `rebuild_combined_buffer`.
    pub(crate) popup_instances: Vec<CellInstance>,
    /// Where the completion menu and the card beside it are.
    pub(crate) menu: crate::ui::popup::MenuPlace,
    /// What the completion menu was drawn from.
    pub(crate) menu_book: crate::ui::popup::Book,
    /// What the find bar was drawn from. The bar shares the menu's list.
    pub(crate) find_book: crate::ui::find_bar::Book,
    /// The sidebar: panel, tab entries, status dots — drawn from the
    /// scene.
    pub(crate) sidebar_instances: Vec<CellInstance>,
    /// Where the sidebar's rows were last drawn, for `sidebar_hit`.
    pub(crate) sidebar_places: crate::ui::sidebar::SidebarPlaces,
    /// What the panel was last drawn from, and how many times it has
    /// sent its lists again. Kept is `None` once the panel is taken
    /// down, or its glyphs have gone stale.
    pub(crate) sidebar_book: crate::ui::sidebar::Book,
    /// Height of the titlebar strip in pixels: where the search bar,
    /// notices and overlays start from. Set by the app's layout.
    pub(crate) content_top: f32,
    /// Padding behavior under alt-screen programs. See [`AltBgPolicy`].
    pub(crate) alt_bg_policy: AltBgPolicy,
    /// The vote on the padding's color under a full-screen program
    /// (Sync mode).
    pub(crate) alt_bg: crate::output::PaddingVote,
    /// Chrome palette — every UI color the renderer paints, resolved
    /// from `[theme]` + `[theme.ui]`. See `flux_types::UiColors`.
    pub(crate) ui: flux_types::UiColors,
    /// The line round the sidebar's open group's box, worked out from
    /// `ui` when it was set.
    pub(crate) sidebar_box_outline: Color,
    /// How the text cursor is drawn, and whether it shows just now
    /// (a blinking cursor is off half the time).
    pub(crate) cursor_style: CursorStyle,
    pub(crate) cursor_on: bool,
    /// Default glyph style applied to cells with no bold/italic flags.
    /// Driven by `[font] weight = "bold"` / `style = "italic"` in the config
    /// file, so users can set a baseline weight the whole terminal inherits.
    pub(crate) default_style: GlyphStyle,
    /// Pixels per point on this screen (2 on Retina). Flux's own
    /// screens are sized in points and multiplied by this.
    pub(crate) ui_scale: f32,
    /// Padding around the terminal grid (pixels).
    pub(crate) padding_x: f32,
    pub(crate) padding_y: f32,
}

impl Renderer {
    /// Create a new renderer attached to a winit window.
    /// Called once at startup. All GPU resources are allocated here.
    ///
    /// # Errors
    ///
    /// If no surface can be made for the window, if no GPU adapter
    /// or device will serve it, or if the icon font built into Flux
    /// cannot be read.
    pub fn new(
        window: Arc<winit::window::Window>,
        font: TerminalFont<'_>,
        default_style: GlyphStyle,
    ) -> Result<Self> {
        let gpu = GpuContext::new(window)?;
        Self::from_gpu(gpu, font, default_style)
    }

    /// Create a renderer with no window, `width` x `height` pixels.
    /// It draws exactly what the windowed one does; read frames back
    /// with [`Renderer::capture`]. Used by tests and the snapshot
    /// example so UI work can be looked at without a display.
    ///
    /// # Errors
    ///
    /// If no GPU adapter or device is to be had, or if the icon font
    /// built into Flux cannot be read.
    pub fn new_headless(
        width: u32,
        height: u32,
        font: TerminalFont<'_>,
        default_style: GlyphStyle,
    ) -> Result<Self> {
        let gpu = GpuContext::headless(width, height)?;
        Self::from_gpu(gpu, font, default_style)
    }

    fn from_gpu(
        gpu: GpuContext,
        font: TerminalFont<'_>,
        default_style: GlyphStyle,
    ) -> Result<Self> {
        let (atlas, drawing) = CellDrawing::with_atlas(&gpu, font)?;
        let instance_buffer = create_instance_buffer(&gpu.device, INITIAL_MAX_CELLS);

        // Colors until the app installs the user's theme.
        let default_theme = flux_types::ResolvedTheme::default();
        let window_w = num::f32_from_u32(gpu.surface_config.width);

        Ok(Self {
            gpu,
            atlas,
            drawing,
            clear_color: default_theme.background,
            effective_clear_color: default_theme.background,
            // Sized for INITIAL_MAX_CELLS; grows if needed.
            instance_buffer,
            instance_capacity: INITIAL_MAX_CELLS,
            lists_unsent: true,
            sent_before_sidebar: 0,
            instance_count: 0,
            pane_instances: std::collections::HashMap::new(),
            pane_gaps: panes::Places::new(),
            pane_scrollbars: std::collections::HashMap::new(),
            changes: crate::ui::changes::Columns::default(),
            frames: frames::Place::new(),
            footer: crate::ui::footer::Footer::default(),
            history: crate::ui::history::Place::default(),
            card: crate::ui::card::Place::default(),
            notice_instances: Vec::new(),
            notice_book: crate::ui::notice::Book::default(),
            notice_area: (0.0, window_w),
            overlay_instances: Vec::new(),
            overlay_book: crate::ui::overlay::Book::default(),
            page_instances: Vec::new(),
            page_book: crate::ui::page::Book::default(),
            dialog_instances: Vec::new(),
            dialog: crate::ui::dialog::DialogPlace::default(),
            titlebar_instances: Vec::new(),
            titlebar_toggle: crate::ui::titlebar::Place::default(),
            input_bars: crate::ui::input_bar::Bars::new(),
            popup_instances: Vec::new(),
            menu: crate::ui::popup::MenuPlace::new(),
            menu_book: crate::ui::popup::Book::default(),
            find_book: crate::ui::find_bar::Book::default(),
            sidebar_instances: Vec::new(),
            sidebar_places: crate::ui::sidebar::SidebarPlaces::none(),
            sidebar_book: crate::ui::sidebar::Book::default(),
            content_top: 0.0,
            alt_bg_policy: AltBgPolicy::Sync,
            alt_bg: crate::output::PaddingVote::new(),
            ui_scale: 1.0,
            padding_x: 0.0,
            padding_y: 0.0,
            sidebar_box_outline: crate::ui::sidebar::box_outline(&default_theme.ui),
            ui: default_theme.ui,
            cursor_style: CursorStyle::default(),
            cursor_on: true,
            default_style,
        })
    }

    /// Push the content area down by `pixels` (the tab bar height).
    pub const fn set_content_top(&mut self, pixels: f32) {
        self.content_top = pixels;
    }

    /// Set the horizontal and vertical padding between the window edge and the grid.
    pub const fn set_padding(&mut self, horizontal: f32, vertical: f32) {
        self.padding_x = horizontal;
        self.padding_y = vertical;
    }

    /// The size of a cell in the current font, in pixels.
    pub const fn cell_metrics(&self) -> CellMetrics {
        CellMetrics {
            baseline_offset: self.atlas.baseline_offset,
            width: self.atlas.cell_width,
            height: self.atlas.cell_height,
        }
    }

    /// Re-rasterize the glyph atlas for a new font or size: a monitor
    /// with a different scale, or the text-size keys. Every glyph
    /// placed before this is stale — the caller rebuilds all text.
    ///
    /// # Errors
    ///
    /// If the font's size is not a positive, finite number. Nothing
    /// is changed then.
    pub fn rebuild_font(&mut self, font: TerminalFont<'_>) -> Result<()> {
        let font_size = font.size;
        anyhow::ensure!(
            font_size.is_finite() && font_size > 0.0,
            "font size must be a positive number, got {font_size}"
        );
        self.atlas.reset(&self.gpu.queue, font);
        self.forget_glyphs();
        Ok(())
    }

    /// Fit the surface to a window now `width` by `height` pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.gpu.resize(width, height);
        let uniforms = Uniforms::ortho(num::f32_from_u32(width), num::f32_from_u32(height));
        self.gpu.queue.write_buffer(
            &self.drawing.uniform_buffer,
            0,
            bytemuck::cast_slice(&[uniforms]),
        );
    }

    /// The family the terminal's text is drawn in: the one asked
    /// for, or, when that is not installed, the known monospace
    /// font used in its place.
    pub fn terminal_family(&self) -> &str {
        &self.atlas.font_family
    }

    /// The family the config asked the terminal's text to be in.
    pub fn terminal_family_asked(&self) -> &str {
        &self.atlas.font_asked
    }

    /// Whether a font of this family is installed, looking at the
    /// system's fonts again if it was not there when they were last
    /// read: a font installed while Flux runs is found. That takes
    /// up to a second, so this is for when a config that names the
    /// family is read, not for every frame. When the fonts are read
    /// again and the terminal's own font was missing, it may be drawn
    /// in now: the caller lays the window out again.
    pub fn find_font_family(&mut self, family: &str) -> bool {
        if self.has_font_family(family) {
            return true;
        }
        let found = self.atlas.find_family(&self.gpu.queue, family);
        if found {
            // The fonts were read again: every glyph is stale.
            self.forget_glyphs();
        }
        found
    }

    /// Read the system's fonts again and draw from them. For tests:
    /// what [`Self::find_font_family`] does when it finds a font
    /// that was installed since launch.
    ///
    /// # Errors
    ///
    /// If the icon font built into Flux cannot be read.
    #[doc(hidden)]
    pub fn read_fonts_again(&mut self) -> Result<()> {
        let (font_system, icon_faces) = atlas::installed_fonts()?;
        self.atlas
            .use_fonts(&self.gpu.queue, font_system, icon_faces);
        self.forget_glyphs();
        Ok(())
    }

    /// Every glyph placed so far may be stale: send nothing of them
    /// until the caller has drawn its text again.
    fn forget_glyphs(&mut self) {
        self.instance_count = 0;
        self.lists_unsent = true;
        self.changes.forget_glyphs();
        self.footer.forget_glyphs();
        self.sidebar_book.stale();
        self.page_book.stale();
        self.overlay_book.stale();
        self.notice_book.stale();
        self.dialog.stale();
        self.titlebar_toggle.stale();
        self.find_book.stale();
        self.history.stale();
        self.card.stale();
        self.input_bars.stale();
        self.menu_book.stale();
        self.pane_gaps.stale();
    }

    /// Whether a font of this family is installed (or compiled in).
    /// Names are compared without regard to case, as fonts are
    /// looked up.
    pub fn has_font_family(&self, family: &str) -> bool {
        atlas::has_font_family(self.atlas.font_system.db(), family)
    }

    /// The icons the icon font has no glyph for: none, unless the
    /// font and the icon list have come apart.
    #[doc(hidden)]
    pub fn missing_icons(&mut self) -> Vec<atlas::Icon> {
        atlas::Icon::ALL
            .into_iter()
            .filter(|icon| {
                self.atlas
                    .shape_icon(&self.gpu.queue, *icon, 32.0)
                    .glyphs
                    .is_empty()
            })
            .collect()
    }
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer").finish_non_exhaustive()
    }
}
