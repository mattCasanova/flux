// The families installed, by name, in the order of the alphabet: every
// one there is to pick from, and those of them a terminal can be drawn
// in, whose letters are all one width.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Families {
    pub every: Vec<String>,
    pub monospace: Vec<String>,
}
