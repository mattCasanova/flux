//! The words for counts and lists.

use flux_git::Totals;

use crate::cards::changes_chip;
use crate::cards::words::plus_minus;
use crate::cards::words::{list_note, title};

fn totals(files: usize, added: usize, removed: usize) -> Totals {
    Totals {
        files,
        added,
        removed,
        left_out: 0,
    }
}

#[test]
fn plus_minus_has_a_true_minus() {
    assert_eq!(plus_minus(6, 3), "+6 \u{2212}3");
    assert_eq!(plus_minus(0, 0), "+0 \u{2212}0");
}

#[test]
fn changes_chip_is_none_at_zero() {
    assert_eq!(changes_chip(&totals(0, 0, 0)), None);
    assert_eq!(
        changes_chip(&totals(3, 6, 3)).as_deref(),
        Some("3 · +6 \u{2212}3")
    );
}

#[test]
fn the_title_counts_files_and_lines() {
    assert_eq!(title(&totals(0, 0, 0)), "0 files");
    assert_eq!(title(&totals(1, 2, 0)), "1 file · +2 \u{2212}0");
    assert_eq!(title(&totals(4, 6, 3)), "4 files · +6 \u{2212}3");
}

#[test]
fn the_list_note_says_empty_filters_and_cut() {
    assert_eq!(list_note(false, &[], false), None);
    assert_eq!(list_note(true, &[], false).as_deref(), Some("No changes"));
    let filters = ["lfs".to_owned(), "crypt".to_owned()];
    assert_eq!(
        list_note(false, &filters, true).as_deref(),
        Some("filters not run: lfs, crypt · git said more than Flux reads")
    );
    assert_eq!(
        list_note(true, &[], true).as_deref(),
        Some("No changes · git said more than Flux reads")
    );
}
