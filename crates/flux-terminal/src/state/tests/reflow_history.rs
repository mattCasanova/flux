//! Blocks at a change of size with the history full. Lines thrown
//! away at its top, pushed there by fewer rows or by a narrower
//! screen, move no count the change is read by: a block whose first
//! line went is lost (past the grid, or cut at the top when the tail
//! of its wrapped line is left), and every other keeps its own rows.

use std::collections::BTreeSet;

use log::Level;

use super::reflow_count::{block, prompt};
use super::reflow_cursor::outputs;
use super::*;
use flux_testlog::{at, logged};

/// A history of 8 lines at 40 columns and 6 rows: `make`, its echo
/// a line of two rows, then `filler` more blocks, each with its own
/// output and code, and the prompt waiting.
fn full(filler: i32) -> TerminalState {
    let mut state = TerminalState::new(40, 6, 8, ResolvedTheme::default());
    let make = format!("make {}", "m".repeat(45));
    block(&mut state, None, &make, &["out 1"], 1);
    for code in 2..filler + 2 {
        block(
            &mut state,
            None,
            &format!("c{code}"),
            &[&format!("out {code}")],
            code,
        );
    }
    prompt(&mut state, None);
    state
}

/// The outcomes a change's summary line counts above zero.
fn outcomes(log: &[(Level, String)]) -> Vec<&'static str> {
    let said = at(log, Level::Debug).join("\n");
    ["past the grid", "cut at the top"]
        .into_iter()
        .filter(|name| said.contains(&format!("{name} ")) && !said.contains(&format!("{name} 0")))
        .collect()
}

/// Every width and height on a full history, wider and narrower,
/// more rows and fewer: the blocks left are the newest, each on its
/// own output with its own code, none logged at error; those lost
/// went past the grid or were cut at the top, and both happen.
/// Wrong build: a wider screen counted from the top after the
/// history is settled (blocks a line or more off, logged as wrong
/// counts).
#[test]
fn a_full_history_loses_only_blocks_whose_first_line_it_threw_away() {
    let mut seen = BTreeSet::new();
    for filler in 0..8 {
        for (cols, rows) in [(20, 3), (20, 9), (80, 3), (80, 9), (30, 2), (100, 2)] {
            let mut state = full(filler);
            let mut before = outputs(&state);
            before.retain(|(_, code)| code.is_some()); // the live prompt is not carried
            let (resized, log) = logged(|| state.resize(cols, rows));
            assert!(resized);
            let case = format!("{filler} blocks more, to {cols} by {rows}");
            assert_eq!(at(&log, Level::Error), Vec::<&str>::new(), "{case}");
            let after = outputs(&state);
            assert!(before.ends_with(&after), "{case}: {before:?} to {after:?}");
            seen.extend(outcomes(&log));
        }
    }
    assert_eq!(seen, BTreeSet::from(["cut at the top", "past the grid"]));
}
