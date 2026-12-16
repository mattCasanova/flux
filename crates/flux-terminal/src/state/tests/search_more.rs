//! More of the search: what is escaped, a query too big to compile,
//! stepping with nothing focused, scrolling a match into view, the
//! count, and the cells that are flagged.

use log::Level;

use super::*;
use crate::state::search::regex_escape;
use crate::test_log::{at, logged};

/// The (row, col) of every cell of `grid` that wears `flag`.
fn flagged(grid: &TerminalGrid, flag: CellFlags) -> Vec<(usize, usize)> {
    (0..grid.rows)
        .flat_map(|row| (0..grid.cols).map(move |col| (row, col)))
        .filter(|&(row, col)| grid.get(row, col).flags.contains(flag))
        .collect()
}

/// Sixty lines on a 24-row screen, `needle` on lines 5, 25 and 45.
/// History holds 37 lines, so they sit at grid lines -32, -12 and 8.
fn sixty_lines_three_needles() -> TerminalState {
    let mut state = TerminalState::new(20, 24, 1000, ResolvedTheme::default());
    feed_sixty_lines(&mut state);
    state
}

fn feed_sixty_lines(state: &mut TerminalState) {
    for i in 0..60 {
        let word = if i % 20 == 5 { "needle" } else { "hay" };
        state.feed(format!("l{i} {word}\r\n").as_bytes());
    }
}

#[test]
fn every_character_a_regex_reads_as_a_sign_is_escaped() {
    for sign in r"\.+*?()|[]{}^$#&-~".chars() {
        assert_eq!(
            regex_escape(&format!("a{sign}b")),
            format!("a\\{sign}b"),
            "{sign}"
        );
    }
    assert_eq!(regex_escape("plain text_1/2:3"), "plain text_1/2:3");
    assert_eq!(regex_escape(""), "");
}

/// Each sign is then found as itself, and only as itself.
#[test]
fn a_query_of_signs_matches_them_and_nothing_else() {
    let mut state = TerminalState::new(40, 4, 100, ResolvedTheme::default());
    state.feed(br"a\b.c+d*e?f(g)h|i[j]k{l}m^n$o#p&q-r~s xyz");
    let mut counts = Vec::new();
    for query in [
        r"\b.c+d*e?f(g)h|i[j]k{l}m^n$o#p&q-r~s",
        "x.z",
        "y*",
        "[xyz]",
    ] {
        assert!(state.search_set(query), "{query}");
        counts.push(state.search_status());
    }
    assert_eq!(
        counts,
        [
            Some((Some(1), 1)),
            Some((None, 0)),
            Some((None, 0)),
            Some((None, 0))
        ]
    );
}

/// A query too big to compile is refused, said in the log, and ends
/// the search that was on.
#[test]
fn a_query_that_cannot_compile_is_refused_and_logged() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.feed(b"needle");
    assert!(state.search_set("needle"));
    assert!(state.search_active());
    let (set, log) = logged(|| state.search_set(&"needle".repeat(30_000)));
    assert!(!set, "refused");
    assert!(!state.search_active(), "and the search is off");
    assert_eq!(state.search_status(), None);
    let warned = at(&log, Level::Warn);
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].starts_with("search regex failed to compile: "),
        "{warned:?}"
    );
}

/// A search that found nothing has no match in focus. Once matches
/// are there, stepping on takes the oldest and stepping back the
/// newest, each scrolled into view.
#[test]
fn stepping_with_nothing_focused_starts_from_the_end_stepped_from() {
    let mut found = Vec::new();
    for forward in [true, false] {
        let mut state = TerminalState::new(20, 24, 1000, ResolvedTheme::default());
        assert!(state.search_set("needle"), "a search with no match is on");
        assert_eq!(state.search_status(), Some((None, 0)));
        feed_sixty_lines(&mut state);
        if forward {
            state.search_next();
        } else {
            state.search_prev();
        }
        found.push((state.search_status(), state.display_offset()));
    }
    // The oldest is at line -32: centered, the view is 44 lines up,
    // but the history is only 37 deep. The newest is in view.
    assert_eq!(found, [(Some((Some(1), 3)), 37), (Some((Some(3), 3)), 0)]);
}

/// A line in view leaves the view alone; a line out of view is
/// brought to the middle row, as far as the scrollback lets it.
#[test]
fn a_line_out_of_view_is_scrolled_to_the_middle() {
    // (scrolled by, the grid line wanted, scrolled by after)
    let cases = [
        (0, 0, 0),
        (0, 23, 0),
        (0, -1, 13),
        (10, -10, 10),
        (10, 5, 10),
        (10, 13, 10),
        (10, 14, 0),
        (10, -11, 23),
        (10, -30, 37),
        (30, 2, 10),
    ];
    for (before, line, after) in cases {
        let mut state = sixty_lines_three_needles();
        state.scroll_lines(before);
        state.scroll_line_into_view(line);
        assert_eq!(state.display_offset(), after, "{line} from {before}");
    }
}

/// Matches that touch are each counted, and one in the last cell of
/// the screen ends the count.
#[test]
fn the_count_takes_matches_that_touch_and_one_in_the_last_cell() {
    let mut state = TerminalState::new(5, 4, 100, ResolvedTheme::default());
    state.feed(b"aaa\r\nb a");
    assert!(state.search_set("a"));
    assert_eq!(state.search_status(), Some((Some(4), 4)));
    let grid = state.grid_snapshot();
    assert_eq!(
        flagged(&grid, CellFlags::SEARCH_MATCH),
        [(0, 0), (0, 1), (0, 2), (1, 2)]
    );
    state.search_prev();
    state.search_prev();
    assert_eq!(state.search_status(), Some((Some(2), 4)));
    // Row 4, column 5: the last cell.
    state.feed(b"\x1b[4;5Hz");
    assert!(state.search_set("z"));
    assert_eq!(state.search_status(), Some((Some(1), 1)));
    let grid = state.grid_snapshot();
    assert_eq!(flagged(&grid, CellFlags::SEARCH_FOCUS), [(3, 4)]);
}

/// Eight short lines on a four-row screen: the matches in view are
/// flagged cell for cell, the focused one as focused, wherever the
/// view is scrolled to.
#[test]
fn the_cells_of_the_matches_in_view_are_flagged_and_no_others() {
    let mut state = TerminalState::new(6, 4, 100, ResolvedTheme::default());
    state.feed(b"ab\r\n..\r\nxab\r\n..\r\n..\r\nabab\r\n..\r\nab");
    assert!(state.search_set("AB"));
    let mut seen = Vec::new();
    let mut look = |state: &mut TerminalState| {
        let grid = state.grid_snapshot();
        seen.push((
            flagged(&grid, CellFlags::SEARCH_MATCH),
            flagged(&grid, CellFlags::SEARCH_FOCUS),
        ));
    };
    look(&mut state);
    state.scroll_lines(3);
    look(&mut state);
    // The match before the newest is out of view: brought to row 2.
    state.search_prev();
    look(&mut state);
    assert_eq!(
        seen,
        [
            (
                vec![(1, 0), (1, 1), (1, 2), (1, 3), (3, 0), (3, 1)],
                vec![(3, 0), (3, 1)]
            ),
            (vec![(1, 1), (1, 2)], vec![]),
            (vec![(2, 0), (2, 1), (2, 2), (2, 3)], vec![(2, 2), (2, 3)]),
        ]
    );
}

/// Scrolled up on a tall screen, a match low in the view is still
/// flagged; so is one that wraps from one row to the next.
#[test]
fn a_match_low_in_a_scrolled_view_and_one_that_wraps_are_flagged() {
    let mut state = sixty_lines_three_needles();
    assert!(state.search_set("l52 hay"));
    state.scroll_lines(5);
    let grid = state.grid_snapshot();
    let cells: Vec<(usize, usize)> = (0..7).map(|col| (20, col)).collect();
    assert_eq!(flagged(&grid, CellFlags::SEARCH_MATCH), cells);
    assert_eq!(flagged(&grid, CellFlags::SEARCH_FOCUS), cells);

    let mut state = TerminalState::new(6, 4, 100, ResolvedTheme::default());
    state.feed(b"1234needle");
    assert!(state.search_set("needle"));
    let grid = state.grid_snapshot();
    assert_eq!(
        flagged(&grid, CellFlags::SEARCH_FOCUS),
        [(0, 4), (0, 5), (1, 0), (1, 1), (1, 2), (1, 3)]
    );
}

/// With no match anywhere the snapshot is plain, scrolled or not.
#[test]
fn a_search_with_no_match_flags_nothing() {
    let mut state = sixty_lines_three_needles();
    assert!(state.search_set("zzz"));
    let mut seen = Vec::new();
    for scrolled in [0, 5] {
        state.scroll_lines(scrolled);
        let grid = state.grid_snapshot();
        seen.push(flagged(&grid, CellFlags::SEARCH_MATCH));
    }
    assert_eq!(seen, [vec![], vec![]]);
    assert_eq!(state.search_status(), Some((None, 0)));
}
