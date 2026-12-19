#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Other(u16),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wheel {
    Lines { x: f32, y: f32 },
    // A trackpad reports how far it moved, in points, not notches.
    Distance { x: f32, y: f32 },
}
