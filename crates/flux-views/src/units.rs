#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Points(pub f32);

// Pixels to a point: 2.0 on a Retina screen.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Scale(pub f64);

impl Points {
    #[must_use]
    pub fn pixels(self, scale: Scale) -> f32 {
        narrow(f64::from(self.0) * scale.0)
    }
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a window's pixels fit an f32; there is no named f64 to f32 conversion"
)]
const fn narrow(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use super::{Points, Scale};

    #[test]
    fn a_point_is_one_pixel_at_scale_one() {
        assert_eq!(Points(230.0).pixels(Scale(1.0)), 230.0);
    }

    #[test]
    fn a_retina_screen_doubles_the_pixels() {
        assert_eq!(Points(230.0).pixels(Scale(2.0)), 460.0);
        assert_eq!(Points(1.5).pixels(Scale(2.0)), 3.0);
    }
}
