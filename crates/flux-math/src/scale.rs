// Pixels to a point: 2 on a Retina screen, 1 on most others, and in
// between (1.25, 1.5) on some Linux and Windows screens. The system
// gives it, and winit checks it is a positive, normal number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale(pub f32);

impl Scale {
    #[must_use]
    pub const fn pixels(self, points: f32) -> f32 {
        points * self.0
    }

    #[must_use]
    pub const fn points(self, pixels: f32) -> f32 {
        pixels / self.0
    }
}

#[cfg(test)]
mod tests {
    use super::Scale;

    const RETINA: Scale = Scale(2.0);

    #[test]
    fn a_point_is_one_pixel_at_scale_one() {
        assert_eq!(Scale(1.0).pixels(230.0), 230.0);
    }

    #[test]
    fn a_retina_screen_has_two_pixels_to_a_point() {
        assert_eq!(RETINA.pixels(230.0), 460.0);
        assert_eq!(RETINA.pixels(1.5), 3.0);
    }

    #[test]
    fn an_odd_pixel_on_retina_is_half_a_point() {
        assert_eq!(RETINA.points(301.0), 150.5);
    }

    #[test]
    fn pixels_and_back_is_where_it_started() {
        let between = Scale(1.25);
        assert_eq!(between.points(between.pixels(96.0)), 96.0);
    }
}
