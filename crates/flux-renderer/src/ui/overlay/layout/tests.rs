//! Tests of the overlay's layout: what goes where, and what gives
//! way in a window too small.

use super::*;

fn row(label: &str, hint: &str) -> OverlayRow {
    OverlayRow {
        label: label.into(),
        hint: hint.into(),
    }
}

fn section(heading: &str, rows: &[(&str, &str)]) -> OverlaySection {
    OverlaySection {
        heading: Some(heading.into()),
        rows: rows.iter().map(|(l, h)| row(l, h)).collect(),
    }
}

fn run<'a>(layout: &'a Layout, text: &str) -> &'a Run {
    layout
        .runs
        .iter()
        .find(|r| r.text == text)
        .unwrap_or_else(|| panic!("no run {text:?} in {:#?}", layout.runs))
}

fn sheet() -> OverlayPanel {
    OverlayPanel {
        title: "Keyboard shortcuts".into(),
        query: None,
        sections: vec![
            section("Tabs", &[("New tab", "Cmd+T"), ("Close tab", "Cmd+W")]),
            section("Panes", &[("Split right", "Cmd+D")]),
            section("Edit", &[("Copy", "Cmd+C"), ("Paste", "Cmd+V")]),
        ],
        selected: None,
        columns: 2,
        footer: "Esc to close".into(),
        min_column_cells: 0,
        clear_backdrop: false,
        menu_at: None,
    }
}

#[test]
fn title_body_and_footer_stack_with_padding() {
    let placed = layout(&sheet(), 200, 60);
    assert_eq!(run(&placed, "Keyboard shortcuts").row, PAD_ROWS);
    let tabs = run(&placed, "Tabs");
    assert_eq!((tabs.col, tabs.row), (PAD_COLS, PAD_ROWS + 2));
    assert_eq!(run(&placed, "New tab").row, tabs.row + 1);
    let footer = run(&placed, "Esc to close");
    assert_eq!(placed.rows, footer.row + 1 + PAD_ROWS);
    assert!(placed.selection.is_none() && placed.cursor.is_none());
}

#[test]
fn sections_flow_into_balanced_columns_without_splitting() {
    let placed = layout(&sheet(), 200, 60);
    let tabs = run(&placed, "Tabs");
    let panes = run(&placed, "Panes");
    let edit = run(&placed, "Edit");
    // 3 + 1 + 2 + 1 + 3 = 10 lines → target 5 per column. Panes'
    // middle falls inside the first column, so it stays with Tabs;
    // Edit starts the second at the top.
    assert_eq!(panes.col, tabs.col);
    assert_eq!(panes.row, tabs.row + 4, "blank line between sections");
    assert!(edit.col > tabs.col);
    assert_eq!(edit.row, tabs.row);
    assert_eq!(run(&placed, "Copy").col, edit.col);
}

#[test]
fn hints_are_right_aligned_within_their_column() {
    let placed = layout(&sheet(), 200, 60);
    let first = run(&placed, "Cmd+T");
    let second = run(&placed, "Cmd+W");
    assert_eq!(first.col + width("Cmd+T"), second.col + width("Cmd+W"));
    // Column is MIN_COLUMN wide here; the hint ends on its edge.
    assert_eq!(first.col + width("Cmd+T"), PAD_COLS + MIN_COLUMN);
    assert_eq!(placed.cols, PAD_COLS * 2 + MIN_COLUMN * 2 + COLUMN_GAP);
}

#[test]
fn palette_has_a_search_line_cursor_and_selection() {
    let palette = OverlayPanel {
        title: "Command palette".into(),
        query: Some("spl".into()),
        sections: vec![OverlaySection {
            heading: None,
            rows: vec![
                row("Split right", "Cmd+D"),
                row("Split down", "Cmd+Shift+D"),
            ],
        }],
        selected: Some(1),
        columns: 1,
        footer: String::new(),
        min_column_cells: 0,
        clear_backdrop: false,
        menu_at: None,
    };
    let placed = layout(&palette, 200, 60);
    let query = run(&placed, "spl");
    assert_eq!(query.row, PAD_ROWS + 2);
    assert_eq!(placed.cursor, Some((query.col + 3, query.row)));
    let picked = run(&placed, "Split down");
    assert_eq!(
        placed.selection,
        Some((picked.col - 1, picked.row, MIN_COLUMN + 2))
    );
    assert_eq!(placed.rows, picked.row + 1 + PAD_ROWS, "no footer rows");
}

#[test]
fn a_narrow_window_truncates_labels_and_keeps_hints() {
    let mut panel = sheet();
    panel.columns = 1;
    panel.sections = vec![section(
        "Panes",
        &[("Focus the pane on the far right side", "Cmd+Alt+Right")],
    )];
    let placed = layout(&panel, 30, 60);
    assert_eq!(placed.cols, 30);
    let hint = run(&placed, "Cmd+Alt+Right");
    assert_eq!(hint.col + width("Cmd+Alt+Right"), 30 - PAD_COLS);
    let label = placed
        .runs
        .iter()
        .find(|r| r.style == Style::Label)
        .expect("label run");
    assert!(label.text.ends_with('…'), "{:?}", label.text);
    assert!(label.col + width(&label.text) + HINT_GAP <= hint.col);
}

#[test]
#[expect(
    clippy::similar_names,
    reason = "`panes` is the run of the \"Panes\" heading and `panel` the sheet laid out; each name is the plain one"
)]
fn a_short_window_gets_more_columns_before_anything_is_cut() {
    let mut panel = sheet();
    panel.columns = 1;
    // Title (2) + footer (2) + padding (2) leaves 3 body lines; one
    // column needs 10. Three columns of one section each fit.
    let placed = layout(&panel, 200, 9);
    assert_eq!(placed.rows, 9);
    for text in ["Tabs", "Panes", "Edit", "Paste", "Esc to close"] {
        run(&placed, text);
    }
    assert!(!placed.runs.iter().any(|r| r.text == "…"));
    let (tabs, panes, edit) = (
        run(&placed, "Tabs"),
        run(&placed, "Panes"),
        run(&placed, "Edit"),
    );
    assert!(tabs.col < panes.col && panes.col < edit.col);
    assert_eq!((tabs.row, panes.row), (edit.row, edit.row));
}

#[test]
fn what_cannot_fit_is_cut_with_a_visible_mark() {
    let mut panel = sheet();
    panel.columns = 1;
    // Too narrow for a second full-width column, too short for one.
    let placed = layout(&panel, 50, 9);
    assert_eq!(placed.rows, 9);
    run(&placed, "Tabs");
    run(&placed, "New tab");
    let mark = run(&placed, "…");
    assert_eq!(mark.row, run(&placed, "New tab").row + 1);
    assert!(!placed.runs.iter().any(|r| r.text == "Panes"));
    run(&placed, "Esc to close");
}

#[test]
fn the_palette_never_reflows_into_columns() {
    let mut panel = sheet();
    panel.columns = 1;
    panel.query = Some(String::new());
    let placed = layout(&panel, 200, 11);
    let tabs = run(&placed, "Tabs");
    assert!(placed.runs.iter().all(|r| r.col <= tabs.col + MIN_COLUMN));
}

/// Every window size, sane or not: no panic, and nothing — text,
/// highlight or cursor — outside the box.
#[test]
fn nothing_is_ever_placed_outside_the_box() {
    let mut palette = sheet();
    palette.columns = 1;
    palette.query = Some("a long query to overflow small boxes".into());
    palette.selected = Some(2);
    for panel in [sheet(), palette, OverlayPanel::default(), menu()] {
        for columns in 0..=3 {
            let panel = OverlayPanel {
                columns,
                ..panel.clone()
            };
            for max_cols in 0..70 {
                for max_rows in 0..30 {
                    let placed = layout(&panel, max_cols, max_rows);
                    let at = format!("{columns} columns in {max_cols}x{max_rows}");
                    assert!(placed.cols <= max_cols.max(1), "{at}");
                    assert!(placed.rows <= max_rows.max(1), "{at}");
                    for run in &placed.runs {
                        assert!(run.row < placed.rows, "{at}: {run:?}");
                        assert!(run.col + width(&run.text) <= placed.cols, "{at}: {run:?}");
                    }
                    if let Some((col, row, cells)) = placed.selection {
                        assert!(row < placed.rows && col + cells <= placed.cols, "{at}");
                    }
                    if let Some((col, row)) = placed.cursor {
                        assert!(row < placed.rows && col < placed.cols, "{at}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_long_query_shows_its_tail() {
    let palette = OverlayPanel {
        title: "Command palette".into(),
        query: Some("abcdefghijklmnopqrstuvwxyz".into()),
        columns: 1,
        ..OverlayPanel::default()
    };
    let placed = layout(&palette, 20, 60);
    let shown = placed
        .runs
        .iter()
        .find(|r| r.style == Style::Label)
        .expect("query run");
    assert!(shown.text.ends_with('z') && !shown.text.starts_with('a'));
    let (cursor_col, _) = placed.cursor.expect("cursor");
    assert!(cursor_col < placed.cols - PAD_COLS + 1);
}

#[test]
fn the_box_widens_for_its_footer_and_for_a_requested_minimum() {
    let mut panel = sheet();
    panel.columns = 1;
    panel.footer = "f".repeat(60);
    let placed = layout(&panel, 200, 60);
    assert_eq!(placed.cols, 60 + PAD_COLS * 2);
    assert_eq!(run(&placed, &panel.footer).text.len(), 60, "not cut");

    panel.footer = String::new();
    panel.min_column_cells = 70;
    assert_eq!(layout(&panel, 200, 60).cols, 70 + PAD_COLS * 2);
    // The window still wins.
    assert_eq!(layout(&panel, 50, 60).cols, 50);
}

/// The plus's menu: two rows, one picked, hung from a point.
fn menu() -> OverlayPanel {
    OverlayPanel {
        sections: vec![OverlaySection {
            heading: None,
            rows: vec![row("New tab", "Cmd+T"), row("New group", "Cmd+Shift+T")],
        }],
        selected: Some(0),
        columns: 1,
        clear_backdrop: true,
        menu_at: Some((30, 80)),
        ..OverlayPanel::default()
    }
}

#[test]
fn a_menu_has_no_title_lines_and_is_as_wide_as_its_rows() {
    let placed = layout(&menu(), 200, 60);
    // Padding, two rows, padding.
    assert_eq!(placed.rows, PAD_ROWS * 2 + 2);
    assert_eq!(run(&placed, "New tab").row, PAD_ROWS);
    assert_eq!(run(&placed, "New group").row, PAD_ROWS + 1);
    // Its widest row, not MIN_COLUMN.
    let widest = width("New group") + HINT_GAP + width("Cmd+Shift+T");
    assert!(widest < MIN_COLUMN);
    assert_eq!(placed.cols, PAD_COLS * 2 + widest);
    assert_eq!(placed.selection, Some((PAD_COLS - 1, PAD_ROWS, widest + 2)));
}

#[test]
fn the_same_rows_not_hung_from_a_point_are_laid_out_as_ever() {
    let panel = OverlayPanel {
        menu_at: None,
        ..menu()
    };
    let placed = layout(&panel, 200, 60);
    // An empty title still takes its two lines, and the floor holds.
    assert_eq!(run(&placed, "New tab").row, PAD_ROWS + 2);
    assert_eq!(placed.rows, PAD_ROWS * 2 + 4);
    assert_eq!(placed.cols, PAD_COLS * 2 + MIN_COLUMN);
}

#[test]
fn a_menu_keeps_one_column_in_a_short_window() {
    let widest = width("New group") + HINT_GAP + width("Cmd+Shift+T");
    // Just tall enough: the two rows, one above the other.
    let fits = layout(&menu(), 200, 4);
    let (a, b) = (run(&fits, "New tab"), run(&fits, "New group"));
    assert_eq!((a.col, a.row + 1), (b.col, b.row));
    // One line short: cut, and still one column as wide as its rows.
    let cut = layout(&menu(), 200, 3);
    assert_eq!(cut.cols, PAD_COLS * 2 + widest, "{cut:#?}");
    run(&cut, "…");
    // A sheet cut the same way is widened into more columns.
    let sheet_like = OverlayPanel {
        menu_at: None,
        ..menu()
    };
    let reflowed = layout(&sheet_like, 200, 5);
    assert!(reflowed.cols > PAD_COLS * 2 + MIN_COLUMN, "{reflowed:#?}");
}

#[test]
fn an_empty_panel_is_still_a_box() {
    let placed = layout(&OverlayPanel::default(), 100, 40);
    assert!(placed.cols >= MIN_COLUMN && placed.rows >= 1);
    assert!(placed.runs.is_empty());
}
