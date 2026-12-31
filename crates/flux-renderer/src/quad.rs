use flux_color::Color;
use flux_drawlist::{Outline, Shadow};
use flux_math::{Rect, Scale};

use crate::atlas::Uv;

// An area of the frame, its edges in pixels from the top left: the
// renderer's own, as only it and the window meet pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PixelRect {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

impl PixelRect {
    // The clip of a quad that has none: every pixel of any frame is
    // inside it.
    pub(crate) const EVERYWHERE: Self = Self {
        left: f32::MIN,
        top: f32::MIN,
        right: f32::MAX,
        bottom: f32::MAX,
    };

    // Each edge on the nearest whole pixel. Rounding the edges, not the
    // size, keeps two rects that touch in points touching in pixels.
    pub(crate) fn from_points(rect: Rect, scale: Scale) -> Self {
        let edge = |points: f32| scale.pixels(points).round();
        Self {
            left: edge(rect.origin.x),
            top: edge(rect.origin.y),
            right: edge(rect.right()),
            bottom: edge(rect.bottom()),
        }
    }

    pub(crate) const fn has_pixels(self) -> bool {
        self.left < self.right && self.top < self.bottom
    }

    // Whether any pixel is in both: one with no width or no height
    // shares none, wherever it is.
    pub(crate) const fn overlaps(self, other: Self) -> bool {
        self.intersection(other).has_pixels()
    }

    // The pixels in both; where there are none, it has none.
    pub(crate) const fn intersection(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }
}

// A box's round corners and the border just inside its edge, in
// pixels, as the old Flux's shader drew them. With a blur the quad is a
// shadow and no box: the box that casts it, grown by the blur on every
// side, its color fading out across that margin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    pub(crate) radius: f32,
    pub(crate) border: f32,
    pub(crate) border_color: Color,
    pub(crate) blur: f32,
}

impl Shape {
    pub(crate) const SQUARE: Self = Self {
        radius: 0.0,
        border: 0.0,
        border_color: Color::new(0.0, 0.0, 0.0, 0.0),
        blur: 0.0,
    };

    // Not on whole pixels: the shader fades a corner's edge across
    // one, so half a pixel of radius is still drawn.
    pub(crate) fn from_points(radius: f32, outline: Option<Outline>, scale: Scale) -> Self {
        Self {
            radius: scale.pixels(radius).max(0.0),
            border: outline.map_or(0.0, |outline| scale.pixels(outline.width).max(0.0)),
            border_color: outline.map_or(Self::SQUARE.border_color, |outline| outline.color),
            blur: 0.0,
        }
    }
}

// The quad of a shadow, cast by a box at `rect` in points. None with no
// blur: a shadow with a hard edge is a second box.
pub(crate) fn shadow_quad(
    rect: Rect,
    radius: f32,
    shadow: Shadow,
    scale: Scale,
    uv: Uv,
) -> Option<Quad> {
    let blur = scale.pixels(shadow.blur);
    if blur <= 0.0 {
        return None;
    }
    let cast = PixelRect::from_points(
        Rect::new(
            rect.origin.x + shadow.right,
            rect.origin.y + shadow.down,
            rect.size.width,
            rect.size.height,
        ),
        scale,
    );
    Some(Quad {
        area: PixelRect {
            left: cast.left - blur,
            top: cast.top - blur,
            right: cast.right + blur,
            bottom: cast.bottom + blur,
        },
        uv,
        color: shadow.color,
        paint: Paint::Tinted,
        shape: Shape {
            radius: scale.pixels(radius).max(0.0),
            blur,
            ..Shape::SQUARE
        },
        clip: PixelRect::EVERYWHERE,
    })
}

// How a quad's pixels take their color, which the shader tells
// apart by one number. A line under text that is not whole is one
// quad however many cells it runs under, and the shader leaves out
// what is between its pieces or off its wave: drawn as a quad to a
// piece, a screen of dotted lines took twice as long as a screen of
// whole ones (`examples/line_time.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Paint {
    // The quad's color, as much of it as the atlas has there: a rect,
    // which samples a white pixel, or a glyph.
    Tinted,
    // The atlas's own colors: an emoji.
    Own,
    // The quad's color along a wave from side to side, one crest and
    // one trough every `period` pixels from the quad's left edge, the
    // line `thick` pixels and the wave as tall as the quad.
    Wave { period: f32, thick: f32 },
    // The quad's color over the first half of every `beat` pixels,
    // the quad's left edge being `from` pixels into one.
    Pieces { beat: f32, from: f32 },
}

impl Paint {
    // The number `quad.wgsl` knows each by, and its two measures.
    pub(crate) const fn for_the_shader(self) -> (f32, [f32; 2]) {
        match self {
            Self::Tinted => (0.0, [0.0, 0.0]),
            Self::Own => (1.0, [0.0, 0.0]),
            Self::Wave { period, thick } => (2.0, [period, thick]),
            Self::Pieces { beat, from } => (3.0, [beat, from]),
        }
    }
}

// A rect, a glyph or an icon, as the GPU draws it: an area of the
// frame, where it samples the atlas, its color and how its pixels
// take it, its shape if it is a box, and the area it shows inside. The clip is each quad's own, and
// the shader tests it, so quads of every clip and of none are one
// buffer and one draw call, in the draw list's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Quad {
    pub(crate) area: PixelRect,
    pub(crate) uv: Uv,
    pub(crate) color: Color,
    pub(crate) paint: Paint,
    pub(crate) shape: Shape,
    pub(crate) clip: PixelRect,
}

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::{Outline, Shadow};
    use flux_math::{Rect, Scale};

    use super::{PixelRect, Shape, shadow_quad};
    use crate::atlas::Uv;

    const WHOLE: PixelRect = PixelRect {
        left: 0.0,
        top: 0.0,
        right: 800.0,
        bottom: 600.0,
    };

    #[test]
    fn a_rect_in_points_is_twice_the_pixels_on_retina() {
        let rect = Rect::new(10.0, 20.0, 30.0, 40.0);
        let area = PixelRect::from_points(rect, Scale(2.0));
        assert_eq!(
            area,
            PixelRect {
                left: 20.0,
                top: 40.0,
                right: 80.0,
                bottom: 120.0,
            }
        );
    }

    #[test]
    fn each_edge_lands_on_the_nearest_whole_pixel() {
        let rect = Rect::new(0.3, 0.0, 10.0, 0.4);
        let area = PixelRect::from_points(rect, Scale(1.0));
        assert_eq!((area.left, area.right, area.bottom), (0.0, 10.0, 0.0));
    }

    #[test]
    fn rects_that_touch_in_points_touch_in_pixels() {
        let between = Scale(1.5);
        let left = PixelRect::from_points(Rect::new(0.0, 0.0, 10.3, 5.0), between);
        let right = PixelRect::from_points(Rect::new(10.3, 0.0, 10.0, 5.0), between);
        assert_eq!(left.right, right.left);
    }

    #[test]
    fn a_shape_in_points_is_twice_the_pixels_on_retina() {
        let outline = Outline {
            width: 1.0,
            color: Color::WHITE,
        };
        assert_eq!(
            Shape::from_points(4.0, Some(outline), Scale(2.0)),
            Shape {
                radius: 8.0,
                border: 2.0,
                border_color: Color::WHITE,
                blur: 0.0,
            }
        );
    }

    const SHADE: Shadow = Shadow {
        blur: 6.0,
        right: 1.0,
        down: 4.0,
        color: Color::new(0.0, 0.0, 0.0, 0.5),
    };

    #[test]
    fn a_shadow_is_its_box_moved_and_grown_by_its_blur_in_pixels() {
        let cast = Rect::new(10.0, 20.0, 30.0, 40.0);
        let quad = shadow_quad(cast, 5.0, SHADE, Scale(2.0), Uv::default());
        let quad = quad.expect("a shadow with a blur");
        assert_eq!(
            quad.area,
            PixelRect {
                left: 10.0,
                top: 36.0,
                right: 94.0,
                bottom: 140.0,
            }
        );
        assert_eq!(
            (quad.shape.radius, quad.shape.blur, quad.shape.border),
            (10.0, 12.0, 0.0)
        );
        assert_eq!(quad.color, SHADE.color);
    }

    #[test]
    fn with_no_blur_there_is_no_shadow() {
        let cast = Rect::new(10.0, 20.0, 30.0, 40.0);
        let hard = Shadow { blur: 0.0, ..SHADE };
        assert_eq!(
            shadow_quad(cast, 5.0, hard, Scale(2.0), Uv::default()),
            None
        );
    }

    #[test]
    fn a_box_with_no_radius_and_no_outline_is_square() {
        assert_eq!(Shape::from_points(0.0, None, Scale(2.0)), Shape::SQUARE);
        assert_eq!(Shape::from_points(-3.0, None, Scale(1.0)), Shape::SQUARE);
    }

    #[test]
    fn a_clip_with_no_size_overlaps_nothing_and_everywhere_overlaps_all() {
        let line = PixelRect {
            left: 400.0,
            right: 400.0,
            ..WHOLE
        };
        assert!(!line.overlaps(WHOLE));
        assert!(!WHOLE.overlaps(line));
        assert!(PixelRect::EVERYWHERE.overlaps(WHOLE));
        let beside = PixelRect {
            left: 800.0,
            right: 900.0,
            ..WHOLE
        };
        assert!(!beside.overlaps(WHOLE), "they only touch");
    }
}
