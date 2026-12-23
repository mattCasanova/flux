use flux_color::Color;
use flux_math::GridSize;
use flux_palette::Palette;

pub(crate) const SIZE: GridSize = GridSize {
    columns: 20,
    rows: 3,
};

pub(crate) const FOREGROUND: Color = Color::from_rgb(0x12, 0x34, 0x56);
pub(crate) const BACKGROUND: Color = Color::from_rgb(0xab, 0xcd, 0xef);
pub(crate) const CURSOR: Color = Color::from_rgb(0xfe, 0xdc, 0xba);

// No theme's colors: no two of them alike, and no color with two
// channels alike, so one answered in another's place, or with its
// channels out of order, is seen. The sixteen go from 01/21/41 up
// by 10/11/12 a color, so the last is f1/c6/f5.
pub(crate) fn palette() -> Palette {
    let mut sixteen = [Color::BLACK; 16];
    for (number, color) in (0_u8..).zip(&mut sixteen) {
        *color = Color::from_rgb(
            0x01 + number * 0x10,
            0x21 + number * 0x0b,
            0x41 + number * 0x0c,
        );
    }
    Palette::new(FOREGROUND, BACKGROUND)
        .with_cursor(CURSOR)
        .with_sixteen(sixteen)
}
