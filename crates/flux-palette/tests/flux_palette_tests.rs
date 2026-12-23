// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_color::Color;
use flux_palette::{Palette, indexed};

// xterm's own levels (its `256colres.pl`): none, then 95 and up by
// 40.
const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

// Sixteen colors no two alike, and no theme's.
fn sixteen() -> [Color; 16] {
    let mut sixteen = [Color::BLACK; 16];
    for (number, color) in (0_u8..).zip(&mut sixteen) {
        *color = Color::from_rgb(number, 100 + number, 200 + number);
    }
    sixteen
}

const FOREGROUND: Color = Color::from_rgb(0x12, 0x34, 0x56);
const BACKGROUND: Color = Color::from_rgb(0xab, 0xcd, 0xef);
const CURSOR: Color = Color::from_rgb(0xfe, 0xdc, 0xba);

fn palette() -> Palette {
    Palette::new(FOREGROUND, BACKGROUND)
        .with_cursor(CURSOR)
        .with_sixteen(sixteen())
}

#[test]
fn the_first_sixteen_of_the_256_are_the_ones_handed_in() {
    let sixteen = sixteen();
    for (number, own) in (0..).zip(sixteen) {
        assert_eq!(indexed(&sixteen, number), own, "{number}");
    }
}

// Its corners, a step along each side, and one from its middle,
// each as xterm draws it.
#[test]
fn a_color_of_the_cube_is_xterms() {
    let sixteen = sixteen();
    for (number, [red, green, blue]) in [
        (16, [0, 0, 0]),
        (17, [0, 0, 95]),
        (18, [0, 0, 135]),
        (21, [0, 0, 255]),
        (22, [0, 95, 0]),
        (46, [0, 255, 0]),
        (52, [95, 0, 0]),
        (110, [135, 175, 215]),
        (196, [255, 0, 0]),
        (208, [255, 135, 0]),
        (226, [255, 255, 0]),
        (231, [255, 255, 255]),
    ] {
        let color = Color::from_rgb(red, green, blue);
        assert_eq!(indexed(&sixteen, number), color, "{number}");
    }
}

#[test]
fn the_cube_is_every_level_of_red_green_and_blue_from_16_with_red_slowest() {
    let sixteen = sixteen();
    let mut number = 16;
    for red in LEVELS {
        for green in LEVELS {
            for blue in LEVELS {
                let color = Color::from_rgb(red, green, blue);
                assert_eq!(indexed(&sixteen, number), color, "{number}");
                number += 1;
            }
        }
    }
    assert_eq!(number, 232, "216 colors, and the grays come next");
}

#[test]
fn the_last_24_are_grays_from_8_up_by_10() {
    let sixteen = sixteen();
    for (number, gray) in (232..=255).zip((8_u8..).step_by(10)) {
        let color = Color::from_rgb(gray, gray, gray);
        assert_eq!(indexed(&sixteen, number), color, "{number}");
    }
    assert_eq!(indexed(&sixteen, 232), Color::from_rgb(8, 8, 8));
    assert_eq!(indexed(&sixteen, 255), Color::from_rgb(238, 238, 238));
}

#[test]
fn the_cube_and_the_grays_are_the_same_whatever_the_sixteen() {
    let (one, other) = (sixteen(), [Color::WHITE; 16]);
    for number in 16..=255 {
        assert_eq!(indexed(&one, number), indexed(&other, number), "{number}");
    }
}

// A palette has no table of its own: whoever answers a program by
// one says the color a cell is drawn in.
#[test]
fn a_palette_says_each_of_the_256_as_the_one_table_does() {
    let palette = palette();
    for number in 0..=u8::MAX {
        assert_eq!(
            palette.indexed(number),
            indexed(palette.sixteen(), number),
            "{number}"
        );
    }
    assert_eq!(palette.indexed(15), Color::from_rgb(15, 115, 215));
    assert_eq!(palette.indexed(110), Color::from_rgb(135, 175, 215));
    assert_eq!(palette.indexed(232), Color::from_rgb(8, 8, 8));
}

#[test]
fn a_palette_reads_back_each_color_it_was_made_with_and_each_it_was_set() {
    let palette = palette();
    assert_eq!(palette.foreground(), FOREGROUND);
    assert_eq!(palette.background(), BACKGROUND);
    assert_eq!(palette.cursor(), CURSOR);
    assert_eq!(palette.sixteen(), &sixteen());
}

// Setting one leaves the other as it was, whichever is set first.
#[test]
fn the_cursor_and_the_sixteen_are_each_set_alone() {
    let cursor_only = Palette::new(FOREGROUND, BACKGROUND).with_cursor(CURSOR);
    let sixteen_only = Palette::new(FOREGROUND, BACKGROUND).with_sixteen(sixteen());
    assert_eq!(cursor_only.cursor(), CURSOR);
    assert_eq!(cursor_only.sixteen(), plain().sixteen());
    assert_eq!(sixteen_only.cursor(), FOREGROUND);
    assert_eq!(sixteen_only.sixteen(), &sixteen());
    assert_eq!(
        cursor_only.with_sixteen(sixteen()),
        sixteen_only.with_cursor(CURSOR)
    );
}

fn plain() -> Palette {
    Palette::new(FOREGROUND, BACKGROUND)
}

// What a theme whose file names no cursor has: the text's color.
#[test]
fn a_palette_whose_cursor_nobody_set_has_it_in_the_texts_color() {
    assert_eq!(plain().cursor(), FOREGROUND);
    assert_eq!(plain().foreground(), FOREGROUND);
    assert_eq!(plain().background(), BACKGROUND);
}

// As xterm has them with no settings: its dim eight, its blue of
// ee, and its bright blue, the one of the sixteen that is no pure
// color.
#[test]
fn a_palette_whose_sixteen_nobody_set_has_xterms_own() {
    let xterms = [
        [0x00, 0x00, 0x00],
        [0xcd, 0x00, 0x00],
        [0x00, 0xcd, 0x00],
        [0xcd, 0xcd, 0x00],
        [0x00, 0x00, 0xee],
        [0xcd, 0x00, 0xcd],
        [0x00, 0xcd, 0xcd],
        [0xe5, 0xe5, 0xe5],
        [0x7f, 0x7f, 0x7f],
        [0xff, 0x00, 0x00],
        [0x00, 0xff, 0x00],
        [0xff, 0xff, 0x00],
        [0x5c, 0x5c, 0xff],
        [0xff, 0x00, 0xff],
        [0x00, 0xff, 0xff],
        [0xff, 0xff, 0xff],
    ];
    let palette = plain();
    for (number, [red, green, blue]) in (0..).zip(xterms) {
        assert_eq!(
            palette.indexed(number),
            Color::from_rgb(red, green, blue),
            "{number}"
        );
    }
}

// A theme, a shell's terminal and the engine all name this crate
// so that a shell's side names no theme: it must name none of them
// back, nor anything that draws, runs or reads a file.
#[test]
fn the_palette_names_no_window_gpu_view_engine_or_file_reader() {
    let manifest = include_str!("../Cargo.toml");
    for banned in [
        "winit",
        "wgpu",
        "toml",
        "flux-renderer",
        "flux-window",
        "flux-drawlist",
        "flux-views",
        "flux-engine",
        "flux-theme",
        "flux-file",
        "flux-config",
        "flux-terminal",
        "flux-screenbuffer",
    ] {
        assert!(
            !manifest.contains(banned),
            "flux-palette must not depend on {banned}: it is colors, and knows nothing of who reads or shows them"
        );
    }
}
