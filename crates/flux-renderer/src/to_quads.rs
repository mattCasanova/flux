use flux_color::Color;
use flux_drawlist::{Icon, Item, Text};
use flux_math::num::{f32_from_i32, f32_from_u32, whole_pixels};
use flux_math::{Rect, Scale};

use crate::atlas::Atlas;
use crate::cell::Cells;
use crate::cell_grid;
use crate::clip::Clipped;
use crate::glyphs::{Glyph, Glyphs, Line};
use crate::icons::Icons;
use crate::quad::{Paint, PixelRect, Quad, Shape, shadow_quad};

// A draw list's items as the quads that draw them, in the list's
// order. It borrows what of the renderer that takes for the length of
// one list, a run of it at a time: glyphs and icons are rasterized into the atlas the first
// time each is met.
pub(crate) struct ToQuads<'a> {
    pub(crate) atlas: &'a mut Atlas,
    pub(crate) glyphs: &'a mut Glyphs,
    pub(crate) cells: &'a Cells,
    pub(crate) icons: &'a mut Icons,
    pub(crate) queue: &'a wgpu::Queue,
    pub(crate) scale: Scale,
}

impl ToQuads<'_> {
    pub(crate) fn of<'i, I>(&mut self, items: I) -> Vec<Quad>
    where
        I: Iterator<Item = (&'i Item, Option<Rect>)>,
    {
        let mut quads = Vec::with_capacity(items.size_hint().0);
        for (item, clip) in items {
            let mut out = Clipped::new(&mut quads, clip, self.scale);
            match item {
                Item::Rect {
                    rect,
                    color,
                    radius,
                    outline,
                } => out.push(Quad {
                    area: PixelRect::from_points(*rect, self.scale),
                    uv: self.atlas.white(),
                    color: *color,
                    paint: Paint::Tinted,
                    shape: Shape::from_points(*radius, *outline, self.scale),
                    clip: PixelRect::EVERYWHERE,
                }),
                Item::Shadow {
                    rect,
                    radius,
                    shadow,
                } => {
                    let white = self.atlas.white();
                    out.extend(shadow_quad(*rect, *radius, *shadow, self.scale, white));
                }
                Item::Text(text) => out.extend(self.text_quads(text)),
                Item::Icon { icon, rect, color } => {
                    out.extend(self.icon_quad(*icon, *rect, *color));
                }
                Item::CellGrid(grid) => cell_grid::add(grid, self, &mut out),
            }
        }
        quads
    }

    fn text_quads(&mut self, text: &Text) -> impl Iterator<Item = Quad> + use<> {
        let line = Line {
            content: &text.content,
            font: text.font,
            scale: self.scale,
        };
        let corner = (
            whole_pixel(text.origin.x, self.scale),
            whole_pixel(text.origin.y, self.scale),
        );
        let color = text.color;
        self.glyphs
            .line(self.atlas, self.queue, line)
            .into_iter()
            .map(move |glyph| glyph_quad(corner, glyph, color))
    }

    // The corner and the side each on whole pixels, apart, so the icon
    // stays square wherever its corner lands.
    fn icon_quad(&mut self, icon: Icon, rect: Rect, color: Color) -> Option<Quad> {
        let square = square_in(rect);
        let side = whole_pixels(self.scale.pixels(square.size.width));
        let uv = self.icons.get(self.atlas, self.queue, icon, side)?;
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
            paint: Paint::Tinted,
            shape: Shape::SQUARE,
            clip: PixelRect::EVERYWHERE,
        })
    }
}

// Text and icons go on whole pixels, as they were rasterized: between
// two, the nearest-pixel sampling would drop or double a column.
pub(crate) const fn whole_pixel(points: f32, scale: Scale) -> f32 {
    scale.pixels(points).round()
}

pub(crate) fn glyph_quad((left, top): (f32, f32), glyph: Glyph, color: Color) -> Quad {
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
        paint: if glyph.own_colors {
            Paint::Own
        } else {
            Paint::Tinted
        },
        shape: Shape::SQUARE,
        clip: PixelRect::EVERYWHERE,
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

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::{Cell, CellGrid, CellRow, DrawList, Fill, Icon, Text};
    use flux_font::{Font, TerminalFace, Weight};
    use flux_math::num::f32_from_u32;
    use flux_math::{Point, Rect, Scale};

    use super::{ToQuads, square_in, whole_pixel};
    use crate::atlas::Atlas;
    use crate::cell::Cells;
    use crate::glyphs::Glyphs;
    use crate::gpu;
    use crate::icons::Icons;
    use crate::quad::{PixelRect, Quad};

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

    const MENLO: TerminalFace<'static> = TerminalFace {
        family: "Menlo",
        line_spacing: 1.2,
    };

    // What `ToQuads` borrows of a renderer, with no window.
    struct Parts {
        queue: wgpu::Queue,
        atlas: Atlas,
        glyphs: Glyphs,
        cells: Cells,
        icons: Icons,
    }

    impl Parts {
        fn open() -> Option<Self> {
            let (_, device, queue) = flux_testgpu::or_skip(gpu::open(&gpu::instance(), None))?;
            Some(Self {
                atlas: Atlas::new(&device, &queue),
                queue,
                glyphs: Glyphs::new(MENLO),
                cells: Cells::default(),
                icons: Icons::default(),
            })
        }

        fn quads(&mut self, list: &DrawList) -> Vec<Quad> {
            ToQuads {
                atlas: &mut self.atlas,
                glyphs: &mut self.glyphs,
                cells: &self.cells,
                icons: &mut self.icons,
                queue: &self.queue,
                scale: Scale(1.0),
            }
            .of(list.clipped())
        }
    }

    const FRAME: Rect = Rect::new(0.0, 0.0, 200.0, 100.0);
    const ICON: Rect = Rect::new(0.0, 60.0, 16.0, 16.0);

    fn two_letters() -> Text {
        Text {
            content: "ab".to_owned(),
            origin: Point::new(0.0, 0.0),
            font: Font::ui(14.0, Weight::Regular),
            color: Color::WHITE,
        }
    }

    // Two cells on row 1, and one fill behind ten columns of it.
    fn two_cells_on_a_fill() -> CellGrid {
        CellGrid {
            origin: Point::new(0.0, 23.0),
            size: 14.0,
            rows: vec![CellRow {
                row: 1,
                cells: vec![
                    Cell::new(0, 'a', Color::WHITE),
                    Cell::new(1, 'b', Color::WHITE),
                ],
            }],
            fills: vec![Fill::new(1, 0..10, Color::WHITE)],
        }
    }

    // A whole list is one run of quads, in its order, for the one
    // call that draws them: a rect, two letters, an icon, and a grid
    // of one fill and two cells are seven. The fill is one quad
    // however many columns it spans, and comes before its grid's
    // characters.
    #[test]
    fn a_list_with_no_clip_is_one_run_of_quads_in_its_order() {
        let Some(mut parts) = Parts::open() else {
            return;
        };
        let mut list = DrawList::new();
        list.rect(FRAME, Color::WHITE);
        list.text(two_letters());
        list.icon(Icon::Plus, ICON, Color::WHITE);
        list.cell_grid(two_cells_on_a_fill());
        let quads = parts.quads(&list);
        assert_eq!(quads.len(), 7);
        assert!(quads.iter().all(|quad| quad.clip == PixelRect::EVERYWHERE));
        let cell = parts.cells.pixels(&mut parts.glyphs, 14.0, Scale(1.0));
        let (wide, tall) = (f32_from_u32(cell.width), f32_from_u32(cell.height));
        assert_eq!(
            quads[4].area,
            PixelRect {
                left: 0.0,
                top: 23.0 + tall,
                right: 10.0 * wide,
                bottom: 2.0_f32.mul_add(tall, 23.0),
            },
            "the fill: ten cells of row 1"
        );
        assert_eq!(quads[4].uv, parts.atlas.white());
    }

    // Whatever its place in the grid's list, a fill over the text
    // comes after the grid's last character, and one under it before
    // the first: one run still, for the one draw call. It is over
    // its own grid's text and nothing more: what the list has after
    // the grid (a notice) is over it.
    #[test]
    fn a_grid_s_quads_are_the_fills_under_its_text_its_characters_and_the_fills_over_it() {
        let Some(mut parts) = Parts::open() else {
            return;
        };
        let fill = |red| Fill::new(1, 0..2, Color::new(red, 0.0, 0.0, 1.0));
        let mut list = DrawList::new();
        list.cell_grid(CellGrid {
            fills: vec![
                fill(0.1).over_text(),
                fill(0.2),
                fill(0.3).over_text(),
                fill(0.4),
            ],
            ..two_cells_on_a_fill()
        });
        list.rect(
            Rect::new(0.0, 0.0, 5.0, 5.0),
            Color::new(0.5, 0.0, 0.0, 1.0),
        );
        let quads = parts.quads(&list);
        let reds: Vec<f32> = quads.iter().map(|quad| quad.color.r).collect();
        assert_eq!(reds, [0.2, 0.4, 1.0, 1.0, 0.1, 0.3, 0.5]);
    }

    // A block element is rects of the atlas's white pixel, as a fill
    // is: no glyph of it is made, whatever its weight and its slant,
    // and a shade is one rect, part clear.
    #[test]
    fn a_block_element_is_rects_in_its_cell_and_no_glyph() {
        let Some(mut parts) = Parts::open() else {
            return;
        };
        let mut list = DrawList::new();
        list.cell_grid(CellGrid {
            origin: Point::new(0.0, 0.0),
            size: 14.0,
            rows: vec![CellRow {
                row: 0,
                cells: vec![
                    Cell::new(0, '█', Color::WHITE),
                    Cell::new(1, '▛', Color::WHITE).bold().italic(),
                    Cell::new(2, '▒', Color::WHITE),
                ],
            }],
            fills: Vec::new(),
        });
        let quads = parts.quads(&list);
        assert_eq!(quads.len(), 4, "one, two for three quadrants, and one");
        assert!(quads.iter().all(|quad| quad.uv == parts.atlas.white()));
        let cell = parts.cells.pixels(&mut parts.glyphs, 14.0, Scale(1.0));
        let (wide, tall) = (f32_from_u32(cell.width), f32_from_u32(cell.height));
        let cell_at = |column: f32| PixelRect {
            left: column * wide,
            top: 0.0,
            right: (column + 1.0) * wide,
            bottom: tall,
        };
        assert_eq!(quads[0].area, cell_at(0.0));
        assert_eq!(
            (quads[0].color, quads[1].color),
            (Color::WHITE, Color::WHITE)
        );
        assert_eq!(quads[3].area, cell_at(2.0));
        assert_eq!(quads[3].color, Color::new(1.0, 1.0, 1.0, 0.5));
    }

    // The same things, some in one clip and some in another, are the
    // same one run, each quad carrying its own clip: a build that
    // clipped by the GPU's scissor would need a run a clip. The last
    // rect is wholly outside its clip and is no quad at all.
    #[test]
    fn a_list_with_clips_is_one_run_of_quads_too() {
        let Some(mut parts) = Parts::open() else {
            return;
        };
        let first = Rect::new(0.0, 0.0, 150.0, 90.0);
        let second = Rect::new(0.0, 0.0, 100.0, 80.0);
        let mut list = DrawList::new();
        list.rect(FRAME, Color::WHITE);
        list.clip(first, |inside| {
            inside.rect(FRAME, Color::WHITE);
            inside.text(two_letters());
        });
        list.clip(second, |inside| {
            inside.icon(Icon::Plus, ICON, Color::WHITE);
            inside.cell_grid(two_cells_on_a_fill());
            inside.rect(Rect::new(150.0, 0.0, 50.0, 100.0), Color::WHITE);
        });
        let first = PixelRect::from_points(first, Scale(1.0));
        let second = PixelRect::from_points(second, Scale(1.0));
        let clips: Vec<PixelRect> = parts.quads(&list).iter().map(|quad| quad.clip).collect();
        let everywhere = PixelRect::EVERYWHERE;
        assert_eq!(
            clips,
            [
                everywhere, first, first, first, second, second, second, second
            ]
        );
    }
}
