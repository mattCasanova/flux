//! A color as four channels, each from 0 to 1. Taken from the old
//! `flux-types`.

/// A color as four channels, each from 0.0 to 1.0, in sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    /// Red.
    pub r: f32,
    /// Green.
    pub g: f32,
    /// Blue.
    pub b: f32,
    /// Alpha: 0.0 is clear, 1.0 is opaque.
    pub a: f32,
}

impl Color {
    /// Opaque white.
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);

    /// A color from its four channels, each from 0.0 to 1.0.
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub(crate) fn to_wgpu(self) -> wgpu::Color {
        wgpu::Color {
            r: f64::from(self.r),
            g: f64::from(self.g),
            b: f64::from(self.b),
            a: f64::from(self.a),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn each_channel_reaches_the_gpu_unchanged() {
        let color = Color::new(1.0, 0.5, 0.25, 0.0);
        assert_eq!(
            color.to_wgpu(),
            wgpu::Color {
                r: 1.0,
                g: 0.5,
                b: 0.25,
                a: 0.0,
            }
        );
    }

    #[test]
    fn white_is_every_channel_full() {
        assert_eq!(Color::WHITE.to_wgpu(), wgpu::Color::WHITE);
    }
}
