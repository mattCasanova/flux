// The room kept empty just inside a rect's edges, in points: `across`
// at its left and again at its right, `down` at its top and again at
// its bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Padding {
    pub across: f32,
    pub down: f32,
}

impl Padding {
    pub const NONE: Self = Self::new(0.0, 0.0);

    #[must_use]
    pub const fn new(across: f32, down: f32) -> Self {
        Self { across, down }
    }
}
