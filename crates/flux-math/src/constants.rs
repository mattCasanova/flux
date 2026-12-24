// The most a part of a row is: the f32 just under one.
pub(crate) const MOST_ROW_PART: f32 = 1.0 - f32::EPSILON / 2.0;

// Whole numbers this large are still f32s one apart, and no
// terminal keeps as many rows.
pub(crate) const MOST_ROWS: f32 = 16_777_216.0;

// A view this near a whole row is at that row. Far more than the
// parts of a row a trackpad sends come out wrong by when they are
// added in an f32, and far less than a pixel of any cell: a
// thousandth of a row 40 pixels tall is a twenty-fifth of a pixel.
pub(crate) const NEAR_A_ROW: f32 = 0.001;
