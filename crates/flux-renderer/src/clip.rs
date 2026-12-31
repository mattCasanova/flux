use flux_math::{Rect, Scale};

use crate::quad::{PixelRect, Quad};

// Where one item's quads go: each is given the item's clip, cut by
// its own if it has one, and one wholly outside it is left out, so
// what cannot show costs the GPU nothing. An item with no clip is
// handed on as it is.
pub(crate) struct Clipped<'a> {
    quads: &'a mut Vec<Quad>,
    clip: Option<PixelRect>,
}

impl<'a> Clipped<'a> {
    // The clip's edges go on whole pixels as a rect's do, so a clip
    // and a rect of the same points cover the same pixels.
    pub(crate) fn new(quads: &'a mut Vec<Quad>, clip: Option<Rect>, scale: Scale) -> Self {
        Self {
            quads,
            clip: clip.map(|rect| PixelRect::from_points(rect, scale)),
        }
    }

    pub(crate) fn push(&mut self, quad: Quad) {
        let Some(clip) = self.clip else {
            self.quads.push(quad);
            return;
        };
        let clip = clip.intersection(quad.clip);
        if clip.overlaps(quad.area) {
            self.quads.push(Quad { clip, ..quad });
        }
    }
}

impl Extend<Quad> for Clipped<'_> {
    fn extend<Q: IntoIterator<Item = Quad>>(&mut self, iter: Q) {
        for quad in iter {
            self.push(quad);
        }
    }
}

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_math::{Rect, Scale};

    use super::Clipped;
    use crate::atlas::Uv;
    use crate::quad::{Paint, PixelRect, Quad, Shape};

    const fn quad(left: f32, top: f32, right: f32, bottom: f32) -> Quad {
        Quad {
            area: PixelRect {
                left,
                top,
                right,
                bottom,
            },
            uv: Uv {
                left: 0.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            },
            color: Color::WHITE,
            paint: Paint::Tinted,
            shape: Shape::SQUARE,
            clip: PixelRect::EVERYWHERE,
        }
    }

    fn kept(clip: Option<Rect>, scale: Scale, added: &[Quad]) -> Vec<Quad> {
        let mut quads = Vec::new();
        Clipped::new(&mut quads, clip, scale).extend(added.iter().copied());
        quads
    }

    #[test]
    fn with_no_clip_every_quad_is_kept_as_it_is() {
        let far = quad(-500.0, -500.0, -400.0, -400.0);
        assert_eq!(kept(None, Scale(1.0), &[far]), [far]);
    }

    #[test]
    fn a_quad_partly_inside_its_clip_is_kept_whole_and_given_the_clip_in_pixels() {
        let clip = Rect::new(10.0, 10.0, 20.0, 20.0);
        let across_the_edge = quad(50.0, 30.0, 70.0, 50.0);
        let in_pixels = PixelRect {
            left: 20.0,
            top: 20.0,
            right: 60.0,
            bottom: 60.0,
        };
        assert_eq!(
            kept(Some(clip), Scale(2.0), &[across_the_edge]),
            [Quad {
                clip: in_pixels,
                ..across_the_edge
            }]
        );
    }

    #[test]
    fn a_quad_wholly_outside_its_clip_makes_no_instance() {
        let clip = Rect::new(10.0, 10.0, 20.0, 20.0);
        let left_of = quad(0.0, 10.0, 10.0, 30.0);
        let right_of = quad(30.0, 10.0, 40.0, 30.0);
        let above = quad(10.0, 0.0, 30.0, 10.0);
        let below = quad(10.0, 30.0, 30.0, 40.0);
        let inside = quad(29.0, 29.0, 31.0, 31.0);
        let all = [left_of, right_of, above, below, inside];
        let shown = kept(Some(clip), Scale(1.0), &all);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].area, inside.area);
    }

    #[test]
    fn a_quad_with_a_clip_of_its_own_shows_only_where_the_two_overlap() {
        let whole = PixelRect::from_points(Rect::new(0.0, 0.0, 100.0, 100.0), Scale(1.0));
        let own = |clip| Quad {
            clip: PixelRect::from_points(clip, Scale(1.0)),
            area: whole,
            ..quad(0.0, 0.0, 0.0, 0.0)
        };
        let clip = Rect::new(10.0, 10.0, 20.0, 20.0);
        let across_the_edge = own(Rect::new(25.0, 0.0, 50.0, 15.0));
        let beside = own(Rect::new(30.0, 10.0, 50.0, 20.0));
        let added = [across_the_edge, beside];
        assert_eq!(
            kept(Some(clip), Scale(1.0), &added),
            [Quad {
                clip: PixelRect {
                    left: 25.0,
                    top: 10.0,
                    right: 30.0,
                    bottom: 15.0,
                },
                ..across_the_edge
            }]
        );
        assert_eq!(kept(None, Scale(1.0), &added), added);
    }

    #[test]
    fn a_clip_with_no_width_or_no_height_keeps_nothing() {
        let over_it = quad(0.0, 0.0, 100.0, 100.0);
        for clip in [
            Rect::new(50.0, 10.0, 0.0, 20.0),
            Rect::new(10.0, 50.0, 20.0, 0.0),
            Rect::new(50.0, 50.0, -5.0, 20.0),
        ] {
            assert_eq!(kept(Some(clip), Scale(1.0), &[over_it]), [], "{clip:?}");
        }
    }
}
