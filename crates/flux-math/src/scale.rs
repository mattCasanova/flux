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
