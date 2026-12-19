use flux_types::Color;

pub(crate) fn wgpu_color(color: Color) -> wgpu::Color {
    wgpu::Color {
        r: f64::from(color.r),
        g: f64::from(color.g),
        b: f64::from(color.b),
        a: f64::from(color.a),
    }
}

#[cfg(test)]
mod tests {
    use flux_types::Color;

    use super::wgpu_color;

    #[test]
    fn each_channel_reaches_the_gpu_unchanged() {
        assert_eq!(
            wgpu_color(Color::new(1.0, 0.5, 0.25, 0.0)),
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
        assert_eq!(wgpu_color(Color::WHITE), wgpu::Color::WHITE);
    }
}
