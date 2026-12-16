//! Searching the scrollback.

use super::*;

#[test]
fn search_focuses_newest_match_first_and_cycles() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..60 {
        let word = if i % 20 == 5 { "needle" } else { "hay" };
        state.process_bytes(format!("line {i} {word}\r\n").as_bytes());
    }
    // Matches at lines 5, 25, 45. Live screen shows 37..60.
    the_newest_match_is_focused_first(&mut state);
    the_match_before_is_scrolled_to_and_only_its_word_is_flagged(&mut state);
    stepping_past_either_end_wraps(&mut state);
    clearing_the_search_takes_every_flag_off(&mut state);
}

fn the_newest_match_is_focused_first(state: &mut TerminalState) {
    assert!(state.search_set("NEEDLE"), "case-insensitive literal");
    let (pos, total) = state.search_status().unwrap();
    assert_eq!(total, 3);
    assert_eq!(pos, Some(3), "newest match focused first");
    assert_eq!(state.display_offset(), 0, "already visible — no scroll");
}

fn the_match_before_is_scrolled_to_and_only_its_word_is_flagged(state: &mut TerminalState) {
    state.search_prev();
    let (pos, _) = state.search_status().unwrap();
    assert_eq!(pos, Some(2));
    assert!(
        state.display_offset() > 0,
        "scrolled to bring line 25 into view"
    );
    let grid = state.grid_snapshot();
    let focused_rows: Vec<usize> = (0..grid.rows)
        .filter(|&r| (0..grid.cols).any(|c| grid.get(r, c).flags.contains(CellFlags::SEARCH_FOCUS)))
        .collect();
    assert_eq!(focused_rows.len(), 1, "one focused row visible");
    let r = focused_rows[0];
    assert!(TerminalState::grid_row_text(&grid, r).ends_with("needle"));
    // The focused cells are exactly the word.
    let flagged: String = (0..grid.cols)
        .filter(|&c| grid.get(r, c).flags.contains(CellFlags::SEARCH_FOCUS))
        .map(|c| grid.get(r, c).character)
        .collect();
    assert_eq!(flagged, "needle");
}

fn stepping_past_either_end_wraps(state: &mut TerminalState) {
    state.search_prev();
    assert_eq!(state.search_status().unwrap().0, Some(1));
    state.search_prev();
    assert_eq!(state.search_status().unwrap().0, Some(3), "wraps to newest");
    state.search_next();
    assert_eq!(state.search_status().unwrap().0, Some(1), "wraps to oldest");
}

fn clearing_the_search_takes_every_flag_off(state: &mut TerminalState) {
    state.search_clear();
    assert!(!state.search_active());
    let grid = state.grid_snapshot();
    assert!(
            !(0..grid.rows)
                .any(|r| (0..grid.cols)
                    .any(|c| grid.get(r, c).flags.contains(CellFlags::SEARCH_MATCH))),
            "no flags after clear"
        );
}

#[test]
fn search_with_no_match_and_regex_metachars() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(b"price is $5.00 (approx)\r\n");
    assert!(
        state.search_set("$5.00 (approx)"),
        "metacharacters matched literally"
    );
    assert_eq!(state.search_status().unwrap(), (Some(1), 1));
    assert!(state.search_set("zzz"));
    assert_eq!(state.search_status().unwrap(), (None, 0));
    assert!(!state.search_set(""), "empty query clears");
    assert!(!state.search_active());
}
