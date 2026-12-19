#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);

    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    // 0xRRGGBB, as a theme file writes it; fully opaque.
    #[must_use]
    pub const fn hex(rgb: u32) -> Self {
        let [_, r, g, b] = rgb.to_be_bytes();
        Self::new(channel(r), channel(g), channel(b), 1.0)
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

#[expect(
    clippy::as_conversions,
    reason = "f32::from is not const; every u8 fits an f32 exactly"
)]
const fn channel(byte: u8) -> f32 {
    byte as f32 / 255.0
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
    fn hex_reads_red_green_blue_in_that_order() {
        assert_eq!(Color::hex(0x33_66_99), Color::new(0.2, 0.4, 0.6, 1.0));
        assert_eq!(Color::hex(0xff_00_00), Color::new(1.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn hex_ignores_bits_above_the_three_channels() {
        assert_eq!(Color::hex(0xff_00_00_00), Color::new(0.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn white_is_every_channel_full() {
        assert_eq!(Color::WHITE.to_wgpu(), wgpu::Color::WHITE);
    }
}
