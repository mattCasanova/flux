//! Tests of the snapshot's own parts, asked one at a time: where a
//! point of the grid shows, the links read out of rows of text, and
//! the cursor's color.

use alacritty_terminal::index::{Column, Line};
use flux_types::{Color, GridLink, ResolvedTheme};

use super::*;

mod band;
mod header;
mod heading;
mod sticky;
mod styles;
mod wide;

/// A row of text as the snapshot reads it: each character with its
/// column.
fn row(text: &str) -> Vec<(char, usize)> {
    text.chars().enumerate().map(|(col, c)| (c, col)).collect()
}

/// A link as its target and its first and last cell.
type Found = (String, (usize, usize), (usize, usize));

/// Cells a program marked, each with its target; then how many cells
/// each link made of them has.
type Marked = (&'static [((usize, usize), &'static str)], &'static [usize]);

/// The links in rows of text.
fn found(rows: &[&str], runs_on: &[bool]) -> Vec<Found> {
    let text: Vec<Vec<(char, usize)>> = rows.iter().map(|text| row(text)).collect();
    links_in(&text, runs_on, Vec::new())
        .into_iter()
        .map(|link| {
            let (first, last) = (link.cells[0], link.cells[link.cells.len() - 1]);
            (link.target, first, last)
        })
        .collect()
}

fn link(target: &str, first: (usize, usize), last: (usize, usize)) -> Found {
    (target.to_string(), first, last)
}

/// A point shows at its column and at its line plus how far the view
/// is scrolled; above, below or right of the view it does not show.
#[test]
fn a_point_shows_only_inside_the_view() {
    let state = TerminalState::new(5, 4, 100, ResolvedTheme::default());
    // (line, column, scrolled by, where it shows as (column, row))
    let cases = [
        (0, 0, 0, Some((0, 0))),
        (3, 4, 0, Some((4, 3))),
        (4, 0, 0, None),
        (0, 5, 0, None),
        (2, 5, 0, None),
        (-1, 0, 0, None),
        (-1, 2, 1, Some((2, 0))),
        (-2, 0, 1, None),
        (1, 1, 2, Some((1, 3))),
        (2, 1, 2, None),
    ];
    for (line, col, scrolled, shows) in cases {
        let point = Point::new(Line(line), Column(col));
        assert_eq!(
            state.place_in_view(point, scrolled),
            shows,
            "{line} {col} {scrolled}"
        );
    }
}

/// Cells a program marked are one link while they stand side by side
/// (or run on from a row's end to the next row's first cell) with
/// one target; a gap, another target or a jump starts a new link.
#[test]
fn marked_cells_side_by_side_with_one_target_are_one_link() {
    let cases: [Marked; 8] = [
        (&[((0, 0), "a"), ((0, 1), "a"), ((0, 2), "a")], &[3]),
        (&[((0, 0), "a"), ((0, 1), "b")], &[1, 1]),
        (&[((0, 0), "a"), ((0, 2), "a")], &[1, 1]),
        (&[((0, 4), "a"), ((1, 0), "a")], &[2]),
        (&[((0, 4), "a"), ((1, 0), "b")], &[1, 1]),
        (&[((0, 4), "a"), ((1, 1), "a")], &[1, 1]),
        (&[((0, 0), "a"), ((2, 0), "a")], &[1, 1]),
        (&[((1, 4), "a"), ((1, 0), "a")], &[1, 1]),
    ];
    for (marked, lengths) in cases {
        let cells: Vec<(usize, usize)> = marked.iter().map(|(cell, _)| *cell).collect();
        let marked: Vec<((usize, usize), String)> = marked
            .iter()
            .map(|(cell, target)| (*cell, (*target).to_string()))
            .collect();
        let links = links_in(&[Vec::new(), Vec::new(), Vec::new()], &[false; 3], marked);
        let got: Vec<usize> = links.iter().map(|link| link.cells.len()).collect();
        assert_eq!(got, lengths, "{cells:?}");
        let all: Vec<(usize, usize)> = links.into_iter().flat_map(|link| link.cells).collect();
        assert_eq!(all, cells, "every cell, in the order read");
    }
}

/// A line that wraps is read as one, each line once, and a URL is
/// given the cells it stands on.
#[test]
fn urls_are_read_line_by_line_across_the_rows_a_line_wraps_over() {
    let rows = [
        "ab https://exam",
        "ple.com/long/pa",
        "th end",
        "x https://b.example/ y",
        "z https://c.example/",
    ];
    assert_eq!(
        found(&rows, &[true, true, false, false, false]),
        [
            link("https://example.com/long/path", (0, 3), (2, 1)),
            link("https://b.example/", (3, 2), (3, 19)),
            link("https://c.example/", (4, 2), (4, 19)),
        ]
    );
    // Not wrapped, the same rows are three lines and three shorter URLs.
    assert_eq!(
        found(&rows[..3], &[false, false, false]),
        [link("https://exam", (0, 3), (0, 14))]
    );
    assert_eq!(found(&[], &[]), []);
}

/// A URL that the bottom of the screen cuts short is not a link. One
/// that ends before the cut is, and so is one that fills its row to
/// the last cell on a line that goes no further.
#[test]
fn only_a_url_cut_short_by_the_bottom_of_the_screen_is_left_out() {
    // (the rows, which run on, the links)
    let cases: [(&[&str], &[bool], &[&str]); 5] = [
        (&["x", "https://a.example/pa"], &[false, true], &[]),
        (
            &["x", "https://a.example/ so"],
            &[false, true],
            &["https://a.example/"],
        ),
        (
            &["x", "https://a.example/pa"],
            &[false, false],
            &["https://a.example/pa"],
        ),
        (&["go https://a.exa", "mple/pa"], &[true, true], &[]),
        (
            &["go https://a.exa", "mple/pa"],
            &[true, false],
            &["https://a.example/pa"],
        ),
    ];
    for (rows, runs_on, targets) in cases {
        let got: Vec<String> = found(rows, runs_on)
            .into_iter()
            .map(|(target, _, _)| target)
            .collect();
        assert_eq!(got, targets, "{rows:?} {runs_on:?}");
    }
}

/// A program's own links come first; a URL in the text is a link too
/// unless one of its cells is already marked.
#[test]
fn a_url_on_a_marked_cell_is_left_to_the_mark() {
    let text = [row("https://a.example/ https://b.example/")];
    let mark = |col: usize| vec![((0, col), "https://mark.example/".to_string())];
    let targets = |marked| -> Vec<String> {
        links_in(&text, &[false], marked)
            .into_iter()
            .map(|link: GridLink| link.target)
            .collect()
    };
    let (a, b, m) = (
        "https://a.example/",
        "https://b.example/",
        "https://mark.example/",
    );
    assert_eq!(targets(Vec::new()), [a, b]);
    assert_eq!(targets(mark(18)), [m, a, b], "on the blank between them");
    assert_eq!(targets(mark(17)), [m, b], "on the first URL's last cell");
    assert_eq!(targets(mark(19)), [m, a], "on the second URL's first cell");
}

/// Underlining a link's cells leaves the other cells alone, and a
/// cell that was underlined already stays so.
#[test]
fn the_cells_of_a_link_are_underlined_and_no_others() {
    let mut grid = TerminalGrid::new(4, 3);
    let mut styled = *grid.get(1, 2);
    styled.flags = CellFlags::UNDERLINE | CellFlags::BOLD;
    grid.set(1, 2, styled);
    grid.links = vec![GridLink {
        cells: vec![(1, 1), (1, 2), (2, 0)],
        target: "https://a.example/".to_string(),
    }];
    underline_links(&mut grid);
    let flags: Vec<CellFlags> = grid.cells.iter().map(|cell| cell.flags).collect();
    let mut wanted = vec![CellFlags::empty(); 12];
    wanted[5] = CellFlags::UNDERLINE;
    wanted[6] = CellFlags::UNDERLINE | CellFlags::BOLD;
    wanted[8] = CellFlags::UNDERLINE;
    assert_eq!(flags, wanted);
}

/// The names a cell's color can have that no SGR number asks for.
#[test]
fn the_cursors_name_is_the_themes_cursor_color() {
    use alacritty_terminal::vte::ansi::NamedColor;
    let theme = ResolvedTheme {
        foreground: Color::from_rgb(1, 2, 3),
        background: Color::from_rgb(4, 5, 6),
        cursor: Color::from_rgb(7, 8, 9),
        ..ResolvedTheme::default()
    };
    let state = TerminalState::new(5, 4, 100, theme.clone());
    let got = [
        NamedColor::Cursor,
        NamedColor::Background,
        NamedColor::Foreground,
        NamedColor::DimWhite,
    ]
    .map(|name| state.named_color(name));
    // A name the theme has no slot for is drawn as plain text.
    assert_eq!(
        got,
        [
            theme.cursor,
            theme.background,
            theme.foreground,
            theme.foreground
        ]
    );
}
