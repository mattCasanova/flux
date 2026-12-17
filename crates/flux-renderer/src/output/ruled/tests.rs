//! The rules' shapes read pixel by pixel, for spans 7 to 40 pixels
//! wide and 14 to 80 tall: every size a cell of a terminal font comes
//! to.

mod blocks;
mod lines;
mod names;
mod pictures;

use super::{Run, Shape, may_draw, shapes};

/// Every span the tests run over, (width, height).
fn spans() -> impl Iterator<Item = [u32; 2]> {
    (7..=40).flat_map(|width| (14..=80).map(move |height| [width, height]))
}

/// The light thickness the renderer hands over for a cell `width`
/// pixels wide: an eighth of it rounded, at least one.
const fn light_for(width: u32) -> u32 {
    let light = (width + 4) / 8;
    if light == 0 { 1 } else { light }
}

/// The shapes of `character`, which the rules draw.
#[track_caller]
fn drawn(character: char, span: [u32; 2], light: u32) -> Vec<Shape> {
    let Some(shapes) = shapes(character, span, light) else {
        panic!("{character} is drawn by rule");
    };
    shapes.into_iter().flatten().collect()
}

/// How many of `shapes` cover each pixel of the span, row by row.
fn coverage(shapes: &[Shape], span: [u32; 2]) -> Vec<Vec<usize>> {
    let [width, height] = span;
    let covers = |shape: &&Shape, x: u32, y: u32| {
        (shape.left..shape.right).contains(&x) && (shape.top..shape.bottom).contains(&y)
    };
    let count = |x: u32, y: u32| shapes.iter().filter(|s| covers(s, x, y)).count();
    (0..height)
        .map(|y| (0..width).map(|x| count(x, y)).collect())
        .collect()
}

/// The runs of rows that `shapes` paint in column `x`, joined where
/// they touch or overlap.
fn rows_at(shapes: &[Shape], x: u32) -> Vec<Run> {
    let crossing = shapes.iter().filter(|s| (s.left..s.right).contains(&x));
    merged(crossing.map(|s| [s.top, s.bottom]))
}

/// The runs of columns that `shapes` paint in row `y`, joined where
/// they touch or overlap.
fn columns_at(shapes: &[Shape], y: u32) -> Vec<Run> {
    let crossing = shapes.iter().filter(|s| (s.top..s.bottom).contains(&y));
    merged(crossing.map(|s| [s.left, s.right]))
}

/// `runs` in order, empty ones left out, those that touch or overlap
/// made one.
fn merged(runs: impl Iterator<Item = Run>) -> Vec<Run> {
    let mut runs: Vec<Run> = runs.filter(|[start, end]| start < end).collect();
    runs.sort_unstable();
    let mut joined: Vec<Run> = Vec::new();
    for [start, end] in runs {
        match joined.last_mut() {
            Some(last) if start <= last[1] => last[1] = last[1].max(end),
            _ => joined.push([start, end]),
        }
    }
    joined
}

/// The character at `offset` from `first`.
fn nth(first: u32, offset: usize) -> char {
    let code = first + u32::try_from(offset).unwrap();
    char::from_u32(code).unwrap()
}

/// Each shape covers a pixel and lies inside its span,
/// at a share of more than nothing and at most all: for every
/// character the rules draw, every span, and lights from one to three.
#[test]
fn every_shape_lies_inside_its_span() {
    for [width, height] in spans() {
        for light in [1, 2, 3, light_for(width)] {
            for character in '\u{2500}'..='\u{259f}' {
                let Some(shapes) = shapes(character, [width, height], light) else {
                    continue;
                };
                for shape in shapes.into_iter().flatten() {
                    let inside = shape.left < shape.right
                        && shape.right <= width
                        && shape.top < shape.bottom
                        && shape.bottom <= height;
                    assert!(inside, "{character} in {width}x{height}: {shape:?}");
                    assert!(
                        shape.share > 0.0 && shape.share <= 1.0,
                        "{character}: {shape:?}"
                    );
                }
            }
        }
    }
}

/// Of the box drawing and block characters, the rules leave exactly
/// the three diagonals to the font. A character outside them is never
/// theirs. (A build that let any other character through to the font,
/// or drew a diagonal as something else, fails here.)
#[test]
fn only_the_diagonals_are_left_to_the_font() {
    let font: Vec<char> = ('\u{2500}'..='\u{259f}')
        .filter(|&character| shapes(character, [16, 33], 2).is_none())
        .collect();
    assert_eq!(font, ['\u{2571}', '\u{2572}', '\u{2573}']);
    for character in ['\u{24ff}', '\u{25a0}', '\u{2800}', '\u{e0b0}', 'a', ' '] {
        assert!(shapes(character, [16, 33], 2).is_none(), "{character:?}");
    }
}

/// The quick test made before a cell is measured changes no answer:
/// over every character there is, the rules draw one only if it
/// passes. (A build whose quick test leaves out the block elements
/// fails.)
#[test]
fn the_quick_test_changes_no_answer() {
    for character in (0..=0x10_ffff).filter_map(char::from_u32) {
        let drawn = shapes(character, [16, 33], 2).is_some();
        assert_eq!(may_draw(character) && drawn, drawn, "{character:?}");
    }
}
