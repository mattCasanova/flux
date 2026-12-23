// What a cell is of the character written there. Most cells are a
// character of their own. A wide character takes two, and a row too
// narrow for one by a cell is left a cell that is neither.
//
// The two spacers are told apart, as they go different ways when a
// line is wrapped at another width: the one after a wide character
// is that character's second cell and goes wherever it goes, and
// the one at a row's edge is the wrap's own and is at no other
// width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CellKind {
    // A character one cell wide, or nothing.
    #[default]
    Ordinary,
    // The first of a wide character's two cells, which holds it.
    Wide,
    // The second of them, which holds no character.
    WideSpacer,
    // The last cell of a row, left empty where a wide character did
    // not fit: that character starts the next row, and the line
    // goes on there.
    EdgeSpacer,
}
