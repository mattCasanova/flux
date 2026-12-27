// What a letter found is worth, by where in the label it is. The old
// Flux's numbers.
pub(crate) const MATCH: i32 = 1;
pub(crate) const WORD_START: i32 = 8;
pub(crate) const LABEL_START: i32 = 3;
// More than a word's start, so letters typed as a word's first few
// (`co`, "Copy") come before the same letters read as the first of two
// words.
pub(crate) const IN_A_ROW: i32 = 9;
// The letters run to the label's end: `tab` is all of the last word of
// "Previous tab".
pub(crate) const LABEL_END: i32 = 2;
// What a point is worth beside a letter of the label's length: of two
// found alike, the shorter is the nearer.
pub(crate) const POINTS_PER_LETTER: i32 = 100;
