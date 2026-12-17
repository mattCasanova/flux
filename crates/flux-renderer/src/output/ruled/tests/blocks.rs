//! Block elements: eighths, halves, quadrants and shades.

use super::{coverage, drawn, shapes, spans};

/// The shapes of `characters` together cover every pixel of the span
/// once: no gap, no overlap.
#[track_caller]
fn tile(characters: &str, span: [u32; 2]) {
    let shapes: Vec<_> = characters
        .chars()
        .flat_map(|character| drawn(character, span, 1))
        .collect();
    let cover = coverage(&shapes, span);
    let once = cover.iter().flatten().all(|&count| count == 1);
    assert!(once, "{characters} in {span:?}: {cover:?}");
}

/// The edges of the eighths are the design round's table, cut by one
/// truncating rule: a half is the fourth eighth (8 of 17, not 9).
/// (A build that rounds each piece, or halves the span with `round`,
/// is a pixel off at 17, 19 and 23.)
#[test]
fn the_eighths_are_cut_by_one_rule() {
    let heights = [
        (17, [0, 2, 4, 6, 8, 10, 12, 14, 17]),
        (19, [0, 2, 4, 7, 9, 11, 14, 16, 19]),
        (23, [0, 2, 5, 8, 11, 14, 17, 20, 23]),
    ];
    for (height, edges) in heights {
        let top = |character| drawn(character, [10, height], 1)[0].top;
        // `█` starts at edge 0, `▇` at edge 1, … `▁` at edge 7.
        let tops: Vec<u32> = "█▇▆▅▄▃▂▁".chars().map(top).collect();
        assert_eq!(tops, edges[..8], "height {height}");
        let bottom = |character| drawn(character, [10, height], 1)[0].bottom;
        assert_eq!(bottom('▀'), edges[4], "▀ at {height}");
        assert_eq!(top('▄'), edges[4], "▄ at {height}");
        assert_eq!(bottom('▔'), edges[1], "▔ at {height}");
    }
    // At 7 the cut leaves `▏` no pixel; it keeps its first.
    let widths = [
        (7, [0, 1, 1, 2, 3, 4, 5, 6, 7]),
        (9, [0, 1, 2, 3, 4, 5, 6, 7, 9]),
        (11, [0, 1, 2, 4, 5, 6, 8, 9, 11]),
    ];
    for (width, edges) in widths {
        let right = |character| drawn(character, [width, 20], 1)[0].right;
        // `▏` ends at edge 1, `▎` at edge 2, … `█` at edge 8.
        let rights: Vec<u32> = "▏▎▍▌▋▊▉█".chars().map(right).collect();
        assert_eq!(rights, edges[1..], "width {width}");
        let left = |character| drawn(character, [width, 20], 1)[0].left;
        assert_eq!(left('▐'), edges[4], "▐ at {width}");
        assert_eq!(left('▕'), edges[7], "▕ at {width}");
    }
}

/// At every span, a block and the block that is its rest cover the
/// span once between them: `▀` and `▄`, `▌` and `▐`, the four
/// quadrants, each three-quadrant block and the quadrant it leaves.
/// The eighths from the foot and from the left step up to the whole.
#[test]
fn halves_quadrants_and_eighths_tile_the_span() {
    let pairs = [
        "█",
        "▀▄",
        "▌▐",
        "▔▇",
        "▕▉",
        "▘▝▖▗",
        "▙▝",
        "▛▗",
        "▜▖",
        "▟▘",
        "▚▞",
    ];
    for span in spans() {
        for characters in pairs {
            tile(characters, span);
        }
        let [width, height] = span;
        let tops: Vec<u32> = "▁▂▃▄▅▆▇█"
            .chars()
            .map(|c| drawn(c, span, 1)[0].top)
            .collect();
        assert!(tops.is_sorted_by(|a, b| a >= b), "{span:?}: {tops:?}");
        let rights: Vec<u32> = "▏▎▍▌▋▊▉█"
            .chars()
            .map(|c| drawn(c, span, 1)[0].right)
            .collect();
        assert!(rights.is_sorted(), "{span:?}: {rights:?}");
        assert_eq!((tops[7], rights[7]), (0, width), "{span:?}");
        for character in "▁▂▃▄▅▆▇█".chars() {
            assert_eq!(drawn(character, span, 1)[0].bottom, height, "{character}");
        }
    }
}

/// A shade is one rectangle over the whole span at its share of the
/// text color; every other block is drawn in the full color. (A build
/// that draws a shade as a full block fails.)
#[test]
fn a_shade_is_its_share_over_the_whole_span() {
    for span in spans() {
        let [width, height] = span;
        for (character, share) in [('░', 0.25), ('▒', 0.5), ('▓', 0.75)] {
            let shapes = drawn(character, span, 1);
            assert_eq!(shapes.len(), 1, "{character}");
            let shape = shapes[0];
            let whole = [shape.left, shape.right, shape.top, shape.bottom];
            assert_eq!(whole, [0, width, 0, height], "{character} in {span:?}");
            assert!((shape.share - share).abs() < 1e-6, "{character}: {shape:?}");
        }
        for character in ('\u{2580}'..='\u{259f}').filter(|c| !"░▒▓".contains(*c)) {
            let full = drawn(character, span, 1).iter().all(|s| s.share >= 1.0);
            assert!(full, "{character} in {span:?}");
        }
    }
}

/// A piece of the span keeps at least a pixel at any span, down to
/// one: the cut leaves the first eighth none below a span of 8 (`▏`
/// and `▔` from 4 to 7), and wider pieces none below 4. Every block
/// covers a pixel, and the first eighth is the span's first pixel.
/// (A build that cuts with no floor draws nothing for `▏` at 7.)
#[test]
fn a_thin_piece_keeps_a_pixel() {
    for width in 1..=8 {
        for height in 1..=8 {
            let span = [width, height];
            for character in '\u{2580}'..='\u{259f}' {
                let Some(shapes) = shapes(character, span, 1) else {
                    panic!("{character} is drawn by rule");
                };
                let mut shapes = shapes.into_iter().flatten().peekable();
                assert!(shapes.peek().is_some(), "{character} in {span:?}");
                for shape in shapes {
                    let inked = shape.left < shape.right && shape.top < shape.bottom;
                    assert!(inked, "{character} in {span:?}: {shape:?}");
                }
            }
            let thin = drawn('▏', span, 1)[0];
            assert_eq!([thin.left, thin.right], [0, 1], "▏ in {span:?}");
            let thin = drawn('▔', span, 1)[0];
            assert_eq!([thin.top, thin.bottom], [0, 1], "▔ in {span:?}");
        }
    }
}
