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

use std::sync::Arc;

use anyhow::Result;

use crate::atlas::{self, GlyphStyle};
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

/// The renderer — owns all GPU state and renders frames.
pub struct Renderer {
    pub(crate) gpu: GpuContext,
    pub(crate) atlas: atlas::GlyphAtlas,
    pub(crate) pipeline: wgpu::RenderPipeline,
    pub(crate) bind_group: wgpu::BindGroup,
    pub(crate) quad_vertex_buffer: wgpu::Buffer,
    pub(crate) uniform_buffer: wgpu::Buffer,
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
    /// Per-pane bottom-anchor shift in rows (mouse mapping reads it).
    pub(crate) pane_y_shift: std::collections::HashMap<u64, usize>,
    /// Per-pane scrollbar instances.
    pub(crate) pane_scrollbars: std::collections::HashMap<u64, Vec<CellInstance>>,
    /// Split dividers + focused-pane accent, rebuilt by `set_pane_frames`.
    pub(crate) frame_instances: Vec<CellInstance>,
    /// The history panel above an input bar, and where its rows are
    /// (top of the first, height of each, how many).
    pub(crate) history_instances: Vec<CellInstance>,
    pub(crate) history_rows: Option<(f32, f32, usize)>,
    pub(crate) history_rect: Option<flux_types::Rect>,
    /// The card beside a sidebar entry, and where it is.
    pub(crate) card_instances: Vec<CellInstance>,
    pub(crate) card_rect: Option<flux_types::Rect>,
    /// Transient one-line notice (top-center), e.g. close confirmation.
    pub(crate) notice_instances: Vec<CellInstance>,
    /// The text of the notice on screen, if any.
    pub(crate) notice_text: Option<String>,
    /// Left edge of the notice's box on screen, if one is shown.
    pub(crate) notice_left: Option<f32>,
    /// Left edge and width, in pixels, of the strip a notice is
    /// centered in: the window less the sidebar. Set by the app's
    /// layout.
    pub(crate) notice_area: (f32, f32),
    /// The modal overlay panel (cheat sheet, command palette) and its
    /// dimmed backdrop. Drawn last, over everything.
    pub(crate) overlay_instances: Vec<CellInstance>,
    /// The panel on screen, kept to draw it again when only the
    /// pointer moved.
    pub(crate) overlay_panel: Option<crate::ui::overlay::OverlayPanel>,
    /// Where the panel is, in pixels, and where each of its rows is
    /// with the row's index: what the pointer is tested against.
    pub(crate) overlay_rect: Option<flux_types::Rect>,
    pub(crate) overlay_rows: Vec<(flux_types::Rect, usize)>,
    /// The row under the pointer, if any.
    pub(crate) overlay_hover: Option<usize>,
    /// A page shown in place of the panes (the settings screen).
    pub(crate) page_instances: Vec<CellInstance>,
    /// Where the page is, and what on it can be pressed: later
    /// entries lie over earlier ones.
    pub(crate) page_area: Option<flux_types::Rect>,
    pub(crate) page_hits: Vec<(flux_types::Rect, crate::ui::page::PageHit)>,
    /// Custom titlebar strip + its buttons.
    pub(crate) titlebar_instances: Vec<CellInstance>,
    /// Clickable rect of the titlebar's panel-toggle button.
    pub(crate) titlebar_toggle: (f32, f32, f32, f32),
    /// Every pane's input bar — rebuilt by `set_input_bars`.
    pub(crate) input_instances: Vec<CellInstance>,
    /// The autocomplete popup or the search bar (never both). Paint
    /// order is in `rebuild_combined_buffer`.
    pub(crate) popup_instances: Vec<CellInstance>,
    /// The completion menu's rows on screen (their box, the height
    /// of one, how many), and the card beside it.
    pub(crate) menu_rows: Option<(flux_types::Rect, f32, usize)>,
    pub(crate) menu_detail_rect: Option<flux_types::Rect>,
    pub(crate) menu_rect: Option<flux_types::Rect>,
    /// The sidebar: panel, tab entries, status dots — rebuilt by
    /// `set_sidebar`.
    pub(crate) sidebar_instances: Vec<CellInstance>,
    /// Height of the titlebar strip in pixels: where the search bar,
    /// notices and overlays start from. Set by the app's layout.
    pub(crate) content_top: f32,
    /// Padding behavior under alt-screen programs. See [`AltBgPolicy`].
    pub(crate) alt_bg_policy: AltBgPolicy,
    /// Optional padding tint while the viewport is scrolled into
    /// history (cooked mode) — a "not at the live tail" cue.
    pub(crate) scrolled_bg: Option<Color>,
    /// Debounce state for Sync mode: the currently winning perimeter
    /// color (quantized) and how many consecutive frames it has won.
    /// A new color is only committed to the padding after a stable
    /// streak, so partial repaints can't flicker the frame.
    pub(crate) alt_bg_candidate: Option<[u8; 4]>,
    pub(crate) alt_bg_streak: u32,
    /// The committed alt-screen padding color. None = no stable
    /// majority yet → fall back to the theme background.
    pub(crate) alt_bg_committed: Option<Color>,
    /// Chrome palette — every UI color the renderer paints, resolved
    /// from `[theme]` + `[theme.ui]`. See `flux_types::UiColors`.
    pub(crate) ui: flux_types::UiColors,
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
        font_family: &str,
        font_size: f32,
        line_height: f32,
        default_style: GlyphStyle,
    ) -> Result<Self> {
        let gpu = GpuContext::new(window)?;
        Self::from_gpu(gpu, font_family, font_size, line_height, default_style)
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
        font_family: &str,
        font_size: f32,
        line_height: f32,
        default_style: GlyphStyle,
    ) -> Result<Self> {
        let gpu = GpuContext::headless(width, height)?;
        Self::from_gpu(gpu, font_family, font_size, line_height, default_style)
    }

    fn from_gpu(
        gpu: GpuContext,
        font_family: &str,
        font_size: f32,
        line_height: f32,
        default_style: GlyphStyle,
    ) -> Result<Self> {
        let atlas =
            atlas::GlyphAtlas::new(&gpu.device, &gpu.queue, font_family, font_size, line_height)?;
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

        // Pre-allocate instance buffer — sized for INITIAL_MAX_CELLS, grows if needed.
        let instance_buffer = create_instance_buffer(&gpu.device, INITIAL_MAX_CELLS);

        // Colors until the app installs the user's theme.
        let default_theme = flux_types::ResolvedTheme::default();
        let window_w = num::f32_from_u32(gpu.surface_config.width);

        Ok(Self {
            gpu,
            atlas,
            pipeline,
            bind_group,
            quad_vertex_buffer,
            uniform_buffer,
            clear_color: default_theme.background,
            effective_clear_color: default_theme.background,
            instance_buffer,
            instance_capacity: INITIAL_MAX_CELLS,
            lists_unsent: true,
            sent_before_sidebar: 0,
            instance_count: 0,
            pane_instances: std::collections::HashMap::new(),
            pane_y_shift: std::collections::HashMap::new(),
            pane_scrollbars: std::collections::HashMap::new(),
            frame_instances: Vec::new(),
            history_instances: Vec::new(),
            history_rows: None,
            history_rect: None,
            card_instances: Vec::new(),
            card_rect: None,
            notice_instances: Vec::new(),
            notice_text: None,
            notice_left: None,
            notice_area: (0.0, window_w),
            overlay_instances: Vec::new(),
            page_instances: Vec::new(),
            page_area: None,
            page_hits: Vec::new(),
            overlay_panel: None,
            overlay_rect: None,
            overlay_rows: Vec::new(),
            overlay_hover: None,
            titlebar_instances: Vec::new(),
            titlebar_toggle: (0.0, 0.0, 0.0, 0.0),
            input_instances: Vec::with_capacity(64),
            popup_instances: Vec::new(),
            menu_rows: None,
            menu_detail_rect: None,
            menu_rect: None,
            sidebar_instances: Vec::new(),
            content_top: 0.0,
            alt_bg_policy: AltBgPolicy::Sync,
            scrolled_bg: None,
            alt_bg_candidate: None,
            alt_bg_streak: 0,
            alt_bg_committed: None,
            ui_scale: 1.0,
            padding_x: 0.0,
            padding_y: 0.0,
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

    /// Rows of blank space above `pane_id`'s output in bottom-anchor
    /// mode, as of its last `set_pane_grid`. The app's pixel→cell
    /// mapping subtracts this so clicks land on the rows shown.
    pub fn pane_y_shift_rows(&self, pane_id: u64) -> usize {
        self.pane_y_shift.get(&pane_id).copied().unwrap_or(0)
    }

    /// Forget every pane (tab switch): the new tab's panes repaint from
    /// scratch and nothing from the old tab lingers.
    pub fn clear_panes(&mut self) {
        self.pane_instances.clear();
        self.pane_y_shift.clear();
        self.pane_scrollbars.clear();
        self.frame_instances.clear();
        self.rebuild_combined_buffer();
    }

    /// Forget a pane that closed.
    pub fn remove_pane(&mut self, pane_id: u64) {
        self.pane_instances.remove(&pane_id);
        self.pane_y_shift.remove(&pane_id);
        self.pane_scrollbars.remove(&pane_id);
        self.rebuild_combined_buffer();
    }

    /// Draw split dividers (`gutters`) and, when there is more than
    /// one pane, a border around the focused one. Where the pane
    /// meets another, the border runs down the middle of the gutter
    /// between them, over its divider line. Where it is at the edge
    /// of `room` (the space all the panes share) the border goes out
    /// to the same edge of `outer`: the titlebar, the sidebar, the
    /// window's edge — the padding there is inside the border.
    pub fn set_pane_frames(
        &mut self,
        gutters: &[flux_types::Rect],
        focused: Option<flux_types::Rect>,
        room: flux_types::Rect,
        outer: flux_types::Rect,
    ) {
        let divider = self.ui.divider;
        let accent = self.ui.pane_accent;
        let rect = |r: flux_types::Rect, c: Color| CellInstance {
            position: [r.x, r.y],
            size: [r.width, r.height],
            glyph_uv: [0.0, 0.0, 0.0, 0.0],
            fg_color: [c.r, c.g, c.b, c.a],
            bg_color: [c.r, c.g, c.b, c.a],
            shape: [0.0; 4],
        };
        self.frame_instances.clear();
        // Where a line `thick` pixels wide starts in a gutter `gap`
        // wide to lie down its middle, on whole pixels: the divider
        // and the border's side there must be the same pixels.
        let middle = |gap: f32, thick: f32| ((gap - thick) * 0.5).floor();
        // Where an end of a divider is at the room's edge it goes on
        // to the outer edge, through the padding, as the border does.
        let reach = |from: f32, to: f32, room: (f32, f32), outer: (f32, f32)| {
            let from = if (from - room.0).abs() < 1.0 {
                outer.0
            } else {
                from
            };
            let to = if (to - room.1).abs() < 1.0 {
                outer.1
            } else {
                to
            };
            (from, to)
        };
        for g in gutters {
            // A 1px line centered in the gutter.
            let line = if g.width < g.height {
                let (top, bottom) = reach(
                    g.y,
                    g.y + g.height,
                    (room.y, room.y + room.height),
                    (outer.y, outer.y + outer.height),
                );
                flux_types::Rect::new(g.x + middle(g.width, 1.0), top, 1.0, bottom - top)
            } else {
                let (left, right) = reach(
                    g.x,
                    g.x + g.width,
                    (room.x, room.x + room.width),
                    (outer.x, outer.x + outer.width),
                );
                flux_types::Rect::new(left, g.y + middle(g.height, 1.0), right - left, 1.0)
            };
            self.frame_instances.push(rect(line, divider));
        }
        if let Some(f) = focused
            && let Some(gutter) = gutters.first()
        {
            // A side next to another pane lies on the divider
            // between them; a side at the room's edge goes to the
            // outer edge.
            let line = self.ui_scale.round().max(1.0);
            let gap = gutter.width.min(gutter.height);
            let before = gap - middle(gap, 1.0);
            let after = middle(gap, 1.0) + line;
            let at_edge = |pane: f32, edge: f32| (pane - edge).abs() < 1.0;
            let left = if at_edge(f.x, room.x) {
                outer.x
            } else {
                f.x - before
            };
            let top = if at_edge(f.y, room.y) {
                outer.y
            } else {
                f.y - before
            };
            let right = if at_edge(f.x + f.width, room.x + room.width) {
                outer.x + outer.width
            } else {
                f.x + f.width + after
            };
            let bottom = if at_edge(f.y + f.height, room.y + room.height) {
                outer.y + outer.height
            } else {
                f.y + f.height + after
            };
            let (wide, tall) = (right - left, bottom - top);
            for side in [
                flux_types::Rect::new(left, top, wide, line),
                flux_types::Rect::new(left, bottom - line, wide, line),
                flux_types::Rect::new(left, top, line, tall),
                flux_types::Rect::new(right - line, top, line, tall),
            ] {
                self.frame_instances.push(rect(side, accent));
            }
        }
        self.rebuild_combined_buffer();
    }

    /// Re-rasterize the glyph atlas for a new font or size: a monitor
    /// with a different scale, or the text-size keys. Every glyph
    /// placed before this is stale — the caller rebuilds all text.
    ///
    /// # Errors
    ///
    /// If `font_size` is not a positive, finite number. Nothing is
    /// changed then.
    pub fn rebuild_font(
        &mut self,
        font_family: &str,
        font_size: f32,
        line_height: f32,
    ) -> Result<()> {
        anyhow::ensure!(
            font_size.is_finite() && font_size > 0.0,
            "font size must be a positive number, got {font_size}"
        );
        self.atlas
            .reset(&self.gpu.queue, font_family, font_size, line_height);
        self.instance_count = 0;
        self.lists_unsent = true;
        Ok(())
    }

    /// Fit the surface to a window now `width` by `height` pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.gpu.resize(width, height);
        let uniforms = Uniforms::ortho(num::f32_from_u32(width), num::f32_from_u32(height));
        self.gpu
            .queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&[uniforms]));
    }

    /// Whether a font of this family is installed (or compiled in).
    /// Names are compared without regard to case, as fonts are
    /// looked up.
    pub fn has_font_family(&self, family: &str) -> bool {
        self.atlas.font_system.db().faces().any(|face| {
            face.families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(family))
        })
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

    /// Install the resolved chrome palette.
    /// How to draw the text cursor from now on, and whether it shows.
    /// Takes effect when the panes and input bars are next drawn.
    pub const fn set_cursor(&mut self, style: CursorStyle, on: bool) {
        self.cursor_style = style;
        self.cursor_on = on;
    }

    /// The cursor's box in a cell at (`x`, `y`): the whole cell for a
    /// block, a bar along its foot for an underline.
    pub(crate) fn cursor_rect(&self, x: f32, y: f32) -> ([f32; 2], [f32; 2]) {
        let (cell_w, cell_h) = (self.atlas.cell_width, self.atlas.cell_height);
        match self.cursor_style {
            CursorStyle::Block => ([x, y], [cell_w, cell_h]),
            CursorStyle::Underline => {
                let thick = (cell_h * 0.12).round().max(2.0);
                ([x, y + cell_h - thick], [cell_w, thick])
            }
        }
    }

    /// Use these chrome colors from now on.
    pub const fn set_ui_theme(&mut self, ui: flux_types::UiColors) {
        self.ui = ui;
    }

    /// Set the window's background: the color the frame is cleared to,
    /// which shows in the padding. Forgets any padding color taken from
    /// a full-screen program.
    pub const fn set_clear_color(&mut self, color: Color) {
        self.clear_color = color;
        self.effective_clear_color = color;
        // A padding color settled on under a full-screen program was
        // settled on for the old colors: start over, or the window's
        // edge keeps the old theme's background until the program
        // next prints.
        self.alt_bg_candidate = None;
        self.alt_bg_streak = 0;
        self.alt_bg_committed = None;
    }

    /// Set how the padding is colored while a full-screen program has
    /// the grid.
    pub fn set_alt_bg_policy(&mut self, policy: AltBgPolicy) {
        if policy != self.alt_bg_policy {
            // Whatever the old rule had settled on no longer holds.
            self.alt_bg_candidate = None;
            self.alt_bg_streak = 0;
            self.alt_bg_committed = None;
        }
        self.alt_bg_policy = policy;
    }

    /// The rule in force for the padding under a full-screen program.
    pub const fn alt_bg_policy(&self) -> AltBgPolicy {
        self.alt_bg_policy
    }

    /// Tell the renderer how many pixels a point is on this screen.
    /// The caller redraws whatever is on screen afterwards.
    ///
    /// # Panics
    ///
    /// If `scale` is not a positive, finite number.
    pub fn set_ui_scale(&mut self, scale: f32) {
        assert!(
            scale.is_finite() && scale > 0.0,
            "the screen scale must be a positive number, got {scale}"
        );
        self.ui_scale = scale;
    }

    /// Set the font of the UI: `family` by name, or the system's own
    /// for an empty name. False, and nothing changed, if no font of
    /// that name is installed.
    pub fn set_ui_family(&mut self, family: &str) -> bool {
        let family = family.trim();
        if family.is_empty() {
            self.atlas.ui_family = atlas::system_ui_family(&self.atlas.font_system);
            return true;
        }
        // The name as the font itself spells it.
        let found = self.atlas.font_system.db().faces().find_map(|face| {
            face.families
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(family))
                .map(|(name, _)| name.clone())
        });
        match found {
            Some(name) => {
                self.atlas.ui_family = Some(name);
                true
            }
            None => false,
        }
    }

    /// `points` in pixels on this screen.
    pub(crate) fn pt(&self, points: f32) -> f32 {
        points * self.ui_scale
    }

    /// Set the padding tint shown while the view is scrolled up into
    /// history. `None` keeps the plain background.
    pub const fn set_scrolled_background(&mut self, color: Option<Color>) {
        self.scrolled_bg = color;
    }
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer").finish_non_exhaustive()
    }
}
