// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_color::Color;

#[test]
fn hex_reads_red_green_blue_in_that_order() {
    assert_eq!(Color::hex(0x33_66_99), Color::new(0.2, 0.4, 0.6, 1.0));
    assert_eq!(Color::hex(0xff_00_00), Color::new(1.0, 0.0, 0.0, 1.0));
}

#[test]
fn with_alpha_keeps_the_color_and_changes_how_opaque_it_is() {
    assert_eq!(
        Color::new(0.1, 0.2, 0.3, 1.0).with_alpha(0.18),
        Color::new(0.1, 0.2, 0.3, 0.18)
    );
}

#[test]
fn between_two_colors_is_halfway_on_each_channel_and_opaque() {
    let faint = Color::new(0.0, 0.2, 1.0, 0.5).between(Color::new(1.0, 0.4, 1.0, 0.5));
    assert_eq!(faint, Color::new(0.5, 0.3, 1.0, 1.0));
}

#[test]
fn hex_ignores_bits_above_the_three_channels() {
    assert_eq!(Color::hex(0xff_00_00_00), Color::new(0.0, 0.0, 0.0, 1.0));
}

#[test]
fn a_color_from_three_bytes_is_the_one_hex_reads_of_them_and_opaque() {
    assert_eq!(Color::from_rgb(0x33, 0x66, 0x99), Color::hex(0x33_66_99));
    assert_eq!(Color::from_rgb(0, 0, 0), Color::BLACK);
    assert_eq!(Color::from_rgb(255, 255, 255), Color::WHITE);
}

#[test]
fn a_theme_files_color_is_the_same_as_one_written_in_code() {
    assert_eq!(Color::from_hex("#1a1c2b"), Some(Color::hex(0x1a_1c_2b)));
    assert_eq!(Color::from_hex("7aa2f7"), Some(Color::hex(0x7a_a2_f7)));
}

#[test]
fn eight_digits_end_with_how_opaque_it_is() {
    assert_eq!(
        Color::from_hex("#336699cc"),
        Some(Color::new(0.2, 0.4, 0.6, 0.8))
    );
    assert_eq!(
        Color::from_hex("ff00ff00"),
        Some(Color::new(1.0, 0.0, 1.0, 0.0))
    );
}

// Some of these are six or eight bytes long and still no color: the
// old Flux once panicked slicing inside a character, and once read
// `+f` as a digit.
#[test]
fn anything_but_six_or_eight_hex_digits_is_no_color() {
    for bad in [
        "a\u{e9}123",
        "ab\u{20ac}123",
        "#+f+f+f",
        "#12",
        "tomato",
        "",
        "#",
        "#gggggg",
    ] {
        assert_eq!(Color::from_hex(bad), None, "{bad:?}");
    }
}

#[test]
fn a_color_is_written_as_a_theme_file_writes_it() {
    let cases = [
        (Color::new(0.2, 0.4, 0.6, 1.0), "#336699"),
        (Color::new(0.2, 0.4, 0.6, 0.8), "#336699cc"),
        (Color::new(0.0, 0.0, 0.0, 0.0), "#00000000"),
        // Half way rounds up; what is outside 0 to 1 is held to it.
        (Color::new(2.0, -1.0, 0.5, 1.0), "#ff0080"),
        (Color::new(1.0, 1.0, 1.0, 7.0), "#ffffff"),
    ];
    for (color, written) in cases {
        assert_eq!(color.to_hex(), written, "{color:?}");
    }
    let color = Color::new(0.2, 0.4, 0.6, 0.8);
    assert_eq!(Color::from_hex(&color.to_hex()), Some(color));
}

#[test]
fn a_color_made_of_three_bytes_gives_those_bytes_back() {
    for byte in 0..=u8::MAX {
        let (other, third) = (byte.wrapping_add(85), byte.wrapping_add(170));
        assert_eq!(
            Color::from_rgb(byte, other, third).to_rgb(),
            [byte, other, third]
        );
    }
}

// A color a theme works out need be no whole byte a channel. How
// opaque it is is no part of the three.
#[test]
fn the_three_bytes_of_a_color_are_each_channel_s_nearest_and_never_past_either_end() {
    assert_eq!(Color::new(0.5, 0.498, 0.502, 0.1).to_rgb(), [128, 127, 128]);
    assert_eq!(Color::new(-1.0, 2.0, 0.0, 1.0).to_rgb(), [0, 255, 0]);
    assert_eq!(Color::new(0.2, 0.4, 0.6, 0.0).to_rgb(), [51, 102, 153]);
}
