use flux_color::Color;

// The 256 colors a program asks for by number: a palette's sixteen,
// then a cube of six levels a side from 16, then 24 grays from 232.
// The levels and the grays are xterm's.
pub(crate) const CUBE_FIRST: u8 = 16;
pub(crate) const CUBE_SIDE: u8 = 6;
pub(crate) const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
pub(crate) const GRAY_FIRST: u8 = 232;
pub(crate) const GRAY_DARKEST: u8 = 8;
pub(crate) const GRAY_STEP: u8 = 10;

// The sixteen of a palette nobody set them in: xterm's own, as it
// has them with no settings (its `XTerm-col.ad`).
pub(crate) const XTERM_SIXTEEN: [Color; 16] = [
    Color::from_rgb(0x00, 0x00, 0x00),
    Color::from_rgb(0xcd, 0x00, 0x00),
    Color::from_rgb(0x00, 0xcd, 0x00),
    Color::from_rgb(0xcd, 0xcd, 0x00),
    Color::from_rgb(0x00, 0x00, 0xee),
    Color::from_rgb(0xcd, 0x00, 0xcd),
    Color::from_rgb(0x00, 0xcd, 0xcd),
    Color::from_rgb(0xe5, 0xe5, 0xe5),
    Color::from_rgb(0x7f, 0x7f, 0x7f),
    Color::from_rgb(0xff, 0x00, 0x00),
    Color::from_rgb(0x00, 0xff, 0x00),
    Color::from_rgb(0xff, 0xff, 0x00),
    Color::from_rgb(0x5c, 0x5c, 0xff),
    Color::from_rgb(0xff, 0x00, 0xff),
    Color::from_rgb(0x00, 0xff, 0xff),
    Color::from_rgb(0xff, 0xff, 0xff),
];
