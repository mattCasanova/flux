// The same numbers at every run, so a failure can be run again.
pub(crate) struct Dice(u64);

impl Dice {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn below(&mut self, sides: u16) -> u16 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let high = u16::try_from(self.0 >> 48_u32).unwrap_or_else(|error| panic!("{error}"));
        high % sides
    }

    pub(crate) fn between(&mut self, least: u16, most: u16) -> f32 {
        f32::from(least + self.below(most - least))
    }

    pub(crate) fn one_of<T: Copy>(&mut self, of: &[T]) -> T {
        let sides = u16::try_from(of.len()).unwrap_or_else(|error| panic!("{error}"));
        of[usize::from(self.below(sides))]
    }

    pub(crate) fn heads(&mut self) -> bool {
        self.below(2) == 0
    }
}
