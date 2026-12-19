//! The canvas: the one thing a screen draws on.

use crate::atlas::{
    GlyphAtlas, GlyphRegion, GlyphStyle, Icon, Room, UiFace, UiFont, UiLine, UiWeight,
    ui_line_height,
};
use crate::core::CellInstance;
use crate::renderer::Renderer;
use flux_types::{Color, Point, Rect, UiColors, num};

use super::{Band, Outline, Shadow, measure, shape};

/// A row's words: its label, the dimmer line under it (empty for
/// none), and how the label is set.
#[derive(Clone, Copy)]
pub(crate) struct Label<'t> {
    pub text: &'t str,
    pub detail: &'t str,
    pub weight: UiWeight,
    pub color: Color,
    /// The second line's color.
    pub detail_color: Color,
}

/// Where a screen's drawing goes, with what it needs to draw: the
/// screen's scale, the theme's chrome colors, and the glyph cache.
pub(crate) struct Canvas<'a> {
    atlas: &'a mut GlyphAtlas,
    queue: &'a wgpu::Queue,
    scale: f32,
    /// The theme's chrome colors.
    pub ui: &'a UiColors,
    /// What has been drawn so far, in paint order.
    pub out: &'a mut Vec<CellInstance>,
}

impl Renderer {
    /// A canvas for one of this renderer's screens: what is drawn on
    /// it goes to `out`, at the screen's scale, in the colors `ui`.
    pub(crate) const fn canvas<'a>(
        &'a mut self,
        ui: &'a UiColors,
        out: &'a mut Vec<CellInstance>,
    ) -> Canvas<'a> {
        Canvas::new(&mut self.atlas, &self.gpu.queue, self.ui_scale, ui, out)
    }
}

/// UI text in the system's UI font at `size` pixels and `weight`.
const fn sans(size: f32, weight: UiWeight) -> UiFont {
    UiFont {
        size,
        weight,
        face: UiFace::Sans,
    }
}

impl<'a> Canvas<'a> {
    pub(crate) const fn new(
        atlas: &'a mut GlyphAtlas,
        queue: &'a wgpu::Queue,
        scale: f32,
        ui: &'a UiColors,
        out: &'a mut Vec<CellInstance>,
    ) -> Self {
        Self {
            atlas,
            queue,
            scale,
            ui,
            out,
        }
    }

    /// `points` in pixels on this screen.
    pub(crate) fn pt(&self, points: f32) -> f32 {
        points * self.scale
    }

    /// `points` in whole pixels on this screen: what an edge or a
    /// size is laid out at.
    pub(crate) fn px(&self, points: f32) -> f32 {
        measure::px(points, self.scale)
    }

    /// The width of a hairline on this screen: a whole number of
    /// pixels, and at least one.
    pub(crate) fn hairline(&self) -> f32 {
        self.px(measure::HAIRLINE).max(1.0)
    }

    /// An outline a hairline wide, in `color`: as many pixels as
    /// the scale makes it, not rounded to whole ones as
    /// [`Self::hairline`] is.
    pub(crate) fn thin_outline(&self, color: Color) -> Outline {
        Outline {
            width: self.pt(measure::HAIRLINE),
            color,
        }
    }

    // ---- shapes ----

    /// A plain filled box.
    pub(crate) fn fill(&mut self, rect: Rect, color: Color) {
        self.out.push(shape::fill(rect, color));
    }

    /// A filled box with round corners; `radius` in pixels.
    pub(crate) fn rounded(&mut self, rect: Rect, radius: f32, color: Color) {
        self.out.push(shape::rounded(rect, radius, color));
    }

    /// A box with round corners and `outline` just inside its edge;
    /// `radius` in pixels.
    pub(crate) fn outlined(&mut self, rect: Rect, radius: f32, fill: Color, outline: Outline) {
        self.out.push(shape::outlined(rect, radius, fill, outline));
    }

    /// The soft shadow of a box. Draw it before the box.
    pub(crate) fn shadow(&mut self, rect: Rect, radius: f32, shadow: Shadow) {
        self.out.extend(shape::shadow(rect, radius, shadow));
    }

    // ---- text and icons ----

    /// Shape `text` at `size` pixels, cut with `…` to `max_width`.
    pub(crate) fn text(
        &mut self,
        text: &str,
        size: f32,
        weight: UiWeight,
        max_width: f32,
    ) -> UiLine {
        self.fit(text, sans(size, weight), Room::Start(max_width))
    }

    /// Shape `text` at `size` pixels, dropping letters from its
    /// start until what is left fits `max_width`: for text being
    /// typed, whose end must stay in view.
    pub(crate) fn text_tail(
        &mut self,
        text: &str,
        size: f32,
        weight: UiWeight,
        max_width: f32,
    ) -> UiLine {
        self.fit(text, sans(size, weight), Room::End(max_width))
    }

    /// Shape `text` in `font`, cut as `room` says.
    fn fit(&mut self, text: &str, font: UiFont, room: Room) -> UiLine {
        self.atlas.fit_ui(self.queue, text, font, room)
    }

    /// Shape `text` in the terminal's family, upright, at `size`
    /// pixels: a path or code in the chrome. Not cut: monospace, it is
    /// cut to its cells before.
    pub(crate) fn code(&mut self, text: &str, size: f32) -> UiLine {
        let font = UiFont {
            size,
            weight: UiWeight::Regular,
            face: UiFace::Code,
        };
        self.atlas.shape_ui(self.queue, text, font)
    }

    /// A cell of the code face at `size` pixels: its width, and the
    /// height of its line. Code in the chrome is measured in these,
    /// never in the terminal's cells, whose spacing is the shell's.
    pub(crate) fn code_cell(&mut self, size: f32) -> (f32, f32) {
        (self.code("0", size).width, ui_line_height(size))
    }

    /// Draw a shaped line with its left edge at `x` and the top of
    /// its line box at `y`, over whatever is already there.
    pub(crate) fn draw(&mut self, line: &UiLine, x: f32, y: f32, color: Color) {
        // Whole pixels, or every glyph is smeared across two.
        let (x, y) = (x.round(), y.round());
        for glyph in &line.glyphs {
            let at = [x + glyph.x, y + glyph.y];
            self.out.push(inked(at, &glyph.region, color));
        }
    }

    /// The terminal's own cell: its width and height in pixels.
    pub(crate) const fn cell(&self) -> (f32, f32) {
        (self.atlas.cell_width, self.atlas.cell_height)
    }

    /// Draw `text` in the terminal's font, a cell at a time (two for
    /// a wide character), its first cell's top-left corner at `at`: for commands and file
    /// names, which are read as they are typed. The caller cuts it
    /// to the cells there is room for.
    pub(crate) fn mono(&mut self, text: &str, style: GlyphStyle, at: Point, color: Color) {
        let (x, y) = (at.x.round(), at.y.round());
        let (cell_w, _) = self.cell();
        let baseline = self.atlas.baseline_offset;
        for placed in flux_types::cells::placed(text) {
            let ch = placed.character;
            if ch == ' ' {
                continue;
            }
            let region = self.atlas.lookup_char(self.queue, ch, style);
            if region.is_null() {
                continue;
            }
            let at = [
                x + num::f32_from_usize(placed.col) * cell_w + region.placement_left,
                y + baseline - region.placement_top,
            ];
            self.out.push(inked(at, &region, color));
        }
    }

    /// Draw `icon` in the square `size` pixels on a side whose
    /// top-left corner is `at`.
    pub(crate) fn icon(&mut self, icon: Icon, at: Point, size: f32, color: Color) {
        let line = self.atlas.shape_icon(self.queue, icon, size.round());
        self.draw(&line, at.x, at.y, color);
    }

    // ---- parts made of those ----

    /// A floating panel: a soft shadow, then a box with round corners
    /// and a thin border.
    pub(crate) fn panel(&mut self, rect: Rect) {
        let radius = self.pt(measure::PANEL_RADIUS);
        let shadow = Shadow {
            blur: self.pt(measure::PANEL_SHADOW_BLUR),
            right: 0.0,
            down: self.pt(measure::PANEL_SHADOW_DROP),
            color: Color::new(0.0, 0.0, 0.0, measure::PANEL_SHADOW_ALPHA),
        };
        self.shadow(rect, radius, shadow);
        let edge = self.thin_outline(self.ui.divider);
        self.outlined(rect, radius, self.ui.popup_bg, edge);
    }

    /// A status dot filling `rect`: a disc, or a ring when `hollow`.
    pub(crate) fn dot(&mut self, rect: Rect, color: Color, hollow: bool) {
        if hollow {
            let ring = Outline {
                width: self.pt(measure::RING),
                color,
            };
            let clear = Color::new(color.r, color.g, color.b, 0.0);
            self.outlined(rect, rect.width, clear, ring);
        } else {
            self.rounded(rect, rect.width, color);
        }
    }

    /// A text cursor just after text of the label size that ends at
    /// `after`, in the middle of `band`.
    pub(crate) fn caret(&mut self, after: f32, band: Band) {
        let height = (self.pt(measure::LABEL_PT) * 1.25).round();
        self.fill(
            Rect::new(
                (after + self.pt(measure::CARET_GAP)).round(),
                band.center(height),
                self.pt(measure::CARET),
                height,
            ),
            self.ui.cursor,
        );
    }

    /// The faint mark behind a small thing to press under the
    /// pointer: the `words` color it is drawn with, washed thin, so it
    /// shows on any band.
    pub(crate) fn wash(&mut self, rect: Rect, words: Color) {
        let thin = Color::new(words.r, words.g, words.b, measure::HOVER_WASH);
        self.rounded(rect, self.pt(measure::WASH_RADIUS), thin);
    }

    /// The mark behind a row: `color`, with the row radius.
    pub(crate) fn row_mark(&mut self, rect: Rect, color: Color) {
        self.rounded(rect, self.pt(measure::RADIUS), color);
    }

    /// A row's label with its optional second, dimmer line under
    /// it, the pair centered in the height of `row` with their left
    /// edge at `x`, each cut to `room` pixels.
    pub(crate) fn label(&mut self, what: Label<'_>, x: f32, row: Rect, room: f32) {
        let Label {
            text: label,
            detail,
            weight,
            color,
            detail_color,
        } = what;
        let label_size = self.pt(measure::LABEL_PT);
        let detail_size = self.pt(measure::DETAIL_PT);
        let label_line = ui_line_height(label_size);
        let lines = if detail.is_empty() {
            label_line
        } else {
            label_line + ui_line_height(detail_size)
        };
        let top = row.y + ((row.height - lines) * 0.5).round();
        let shaped = self.text(label, label_size, weight, room);
        self.draw(&shaped, x, top, color);
        let shaped = self.text(detail, detail_size, UiWeight::Regular, room);
        self.draw(&shaped, x, top + label_line, detail_color);
    }
}

/// One glyph in `color`, its top-left corner at `at`, with nothing
/// painted round it: it lies on whatever was drawn before.
pub(crate) const fn inked(at: [f32; 2], region: &GlyphRegion, color: Color) -> CellInstance {
    CellInstance {
        position: at,
        size: [region.pixel_width, region.pixel_height],
        glyph_uv: region.uv,
        fg_color: [color.r, color.g, color.b, color.a],
        // The same color with no alpha: the glyph's edge fades out
        // instead of toward some other color.
        bg_color: [color.r, color.g, color.b, 0.0],
        shape: region.shape(),
    }
}
