// The line a program asked for under a cell's text, by its kind
// (`CSI 4 m` and its kinds, `CSI 21 m`). A cell has one of them or
// none, and a later one takes the place of an earlier, so it is not
// a mark: marks are each on or off beside the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Underline {
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

impl Underline {
    pub const ALL: [Self; 5] = [
        Self::Single,
        Self::Double,
        Self::Curly,
        Self::Dotted,
        Self::Dashed,
    ];
}
