use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Item};
use flux_math::num::{f32_from_i32, f32_from_u32, whole_pixels};
use flux_math::{Rect, Scale};

use crate::atlas::Atlas;
use crate::glyphs::{Glyph, Glyphs};
use crate::icons::Icons;
use crate::quads::{PixelRect, Quad, Shape};

// A draw list's items as the quads that draw them, in the list's
// order. It borrows what of the renderer that takes for the length of
// one list: glyphs and icons are rasterized into the atlas the first
// time each is met.
pub(crate) struct ToQuads<'a> {
    pub(crate) atlas: &'a mut Atlas,
    pub(crate) glyphs: &'a mut Glyphs,
    pub(crate) icons: &'a mut Icons,
    pub(crate) queue: &'a wgpu::Queue,
    pub(crate) scale: Scale,
}

impl ToQuads<'_> {
    pub(crate) fn of(mut self, list: &DrawList) -> Vec<Quad> {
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
                    let line = self.glyphs.line(self.atlas, self.queue, text, self.scale);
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
        quads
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
            own_colors: false,
            shape: Shape::SQUARE,
        })
    }
}

// Text and icons go on whole pixels, as they were rasterized: between
// two, the nearest-pixel sampling would drop or double a column.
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
