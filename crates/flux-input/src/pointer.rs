#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Other(u16),
}

// What the pointer is drawn as: the old Flux's shapes, one by one as
// a step needs it. The window makes it the system's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PointerShape {
    #[default]
    Arrow,
    // Over, or holding, an edge that moves left and right.
    SplitAcross,
    // Over, or holding, one that moves up and down.
    SplitDown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wheel {
    Lines { x: f32, y: f32 },
    // A trackpad reports how far it moved, in points, not notches.
    Distance { x: f32, y: f32 },
}
