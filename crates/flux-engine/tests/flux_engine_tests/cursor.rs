use flux_cells::CursorShape;
use flux_config::Config;
use flux_drawlist::{Cell as Drawn, Fill, FillKind, Item};
use flux_engine::{Router, StateStart};
use flux_input::{Input, NamedKey};
use flux_keys::{Action, Keymap};
use flux_mux::Tab;
use flux_testscene::{HalfItsSize, TERMINAL_FONT, named, typed};
use flux_views::TerminalStyle;
use flux_window::App as _;

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, IN_THE_RIGHT_PANE, ON_THE_SEARCH, WINDOW, any_moment, click,
    every_pane, flux, noting, on_a_desk, start_with, told,
};
use crate::engine::running;
use crate::fakes::DeskShells;

// A cursor's lines in the made-up cell, 16 points tall: 2 points,
// and a point for a border.
const FOOT: FillKind = FillKind::Foot { thickness: 2.0 };
const LEFT_EDGE: FillKind = FillKind::LeftEdge { thickness: 2.0 };
const BORDER: FillKind = FillKind::Border { thickness: 1.0 };

// Each pane's fills in the cursor's color, in the panes' order: a
// pane on a desk has no other fill, its program having colored
// nothing.
fn cursors(router: &Router) -> Vec<Vec<Fill>> {
    let color = router.theme().ui.cursor;
    router
        .drawn()
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::CellGrid(grid) => Some(
                grid.fills
                    .iter()
                    .filter(|fill| fill.color == color)
                    .cloned()
                    .collect(),
            ),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .collect()
}

fn one_cursor(router: &Router) -> Fill {
    let cursors = cursors(router);
    assert_eq!(cursors.len(), 1, "one pane on screen");
    let [fill] = &*cursors[0] else {
        panic!("one cursor in the pane: {:?}", cursors[0]);
    };
    fill.clone()
}

// The one pane's one cursor: its column, its row and its kind.
fn cursor(router: &Router) -> (u16, u16, FillKind) {
    let fill = one_cursor(router);
    assert_eq!(fill.columns.len(), 1, "a cursor is one cell wide");
    (fill.columns.start, fill.row, fill.kind)
}

fn kinds(router: &Router) -> Vec<Vec<FillKind>> {
    cursors(router)
        .iter()
        .map(|fills| fills.iter().map(|fill| fill.kind).collect())
        .collect()
}

fn type_text(router: &mut Router, text: &str) {
    for character in text.chars() {
        let _nothing_drawn = router.given(Input::Key(typed(&character.to_string())));
    }
}

#[test]
fn a_new_shell_s_pane_draws_a_block_at_its_top_left() {
    let (router, _desk) = on_a_desk();
    assert_eq!(cursor(&router), (0, 0, FillKind::Whole));
}

// The shell echoes what it is sent, as a real one does: each key is
// sent, the echo fed, the engine told, and the cursor drawn a cell
// on.
#[test]
fn text_typed_to_a_shell_and_echoed_moves_the_cursor_its_pane_draws() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    desk.feed(pane, b"$ ");
    assert!(told(&mut router, pane));
    assert_eq!(cursor(&router), (2, 0, FillKind::Whole));

    type_text(&mut router, "ls");
    assert_eq!(
        cursor(&router),
        (2, 0, FillKind::Whole),
        "a key sent moves nothing: the echo does"
    );
    for (_, bytes) in desk.sent() {
        desk.feed(pane, &bytes);
        assert!(told(&mut router, pane), "the cursor moved");
    }
    assert_eq!(cursor(&router), (4, 0, FillKind::Whole));

    let _sent = router.given(Input::Key(named(NamedKey::Enter)));
    let _enter = desk.sent();
    desk.feed(pane, b"\r\nsrc\r\n$ ");
    assert!(told(&mut router, pane));
    assert_eq!(cursor(&router), (2, 2, FillKind::Whole));
}

// The frame after a move alone, with no cell written, is drawn.
#[test]
fn a_move_of_the_cursor_alone_is_news_that_changes_what_is_drawn() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    desk.feed(pane, b"$ ls");
    assert!(told(&mut router, pane));
    desk.feed(pane, b"\x1b[2D");
    assert!(told(&mut router, pane), "nothing written, and a frame");
    assert_eq!(cursor(&router), (2, 0, FillKind::Whole));
}

#[test]
fn the_character_under_the_block_is_drawn_in_the_theme_s_cursor_text() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    desk.feed(pane, b"ls\x1b[D");
    assert!(told(&mut router, pane));
    assert_eq!(cursor(&router), (1, 0, FillKind::Whole));
    let theme = router.theme();
    let cells: Vec<Drawn> = router
        .drawn()
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::CellGrid(grid) => Some(grid.rows[0].cells.clone()),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .flatten()
        .collect();
    assert_eq!(
        cells,
        [
            Drawn::new(0, 'l', theme.foreground),
            Drawn::new(1, 's', theme.ui.cursor_text)
        ]
    );
}

// `CSI D` moves by a column, whatever is there, and `CSI X` erases
// one: the second of `界`, which leaves its first alone.
#[test]
fn a_cursor_moved_onto_a_wide_character_covers_both_its_cells_until_one_is_erased() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    for (written, columns) in [
        ("$ 世界", 6..7),
        ("\x1b[D", 4..6),
        ("\x1b[D", 4..6),
        ("\x1b[D", 2..4),
        ("\x1b[2D", 1..2),
        ("\x1b[4C\x1b[X", 5..6),
        ("\x1b[D", 4..5),
    ] {
        desk.feed(pane, written.as_bytes());
        assert!(told(&mut router, pane));
        let cursor = Fill::new(0, columns, router.theme().ui.cursor);
        assert_eq!(one_cursor(&router), cursor, "{written:?}");
    }
}

#[test]
fn a_cursor_its_program_hid_is_not_drawn_until_it_is_shown_again() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    desk.feed(pane, b"vi\x1b[?25l");
    assert!(told(&mut router, pane));
    assert_eq!(kinds(&router), [[]]);
    desk.feed(pane, b"\x1b[?25h");
    assert!(told(&mut router, pane));
    assert_eq!(cursor(&router), (2, 0, FillKind::Whole));
}

#[test]
fn the_shape_a_program_asks_for_is_drawn_and_the_settings_again_once_it_takes_it_back() {
    let (mut router, desk) = on_a_desk();
    let pane = every_pane(&router)[0];
    for (asking, kind) in [
        (&b"\x1b[6 q"[..], LEFT_EDGE),
        (b"\x1b[4 q", FOOT),
        (b"\x1b[2 q", FillKind::Whole),
        (b"\x1b[5 q", LEFT_EDGE),
        (b"\x1b[0 q", FillKind::Whole),
    ] {
        desk.feed(pane, asking);
        assert!(told(&mut router, pane));
        assert_eq!(cursor(&router), (0, 0, kind), "{asking:?}");
    }
}

// `[cursor] style`, as the state is handed it.
#[test]
fn the_settings_shape_is_drawn_where_a_program_asks_for_none() {
    let (shells, desk) = DeskShells::new();
    let start = StateStart {
        terminal: TerminalStyle::new(TERMINAL_FONT).with_cursor(CursorShape::Underline),
        ..start_with(
            WINDOW,
            Keymap::defaults(),
            Config::default().sidebar,
            Box::new(shells),
        )
    };
    let mut router = Router::new(start, any_moment());
    assert_eq!(cursor(&router), (0, 0, FOOT));
    let pane = every_pane(&router)[0];
    desk.feed(pane, b"\x1b[2 q");
    assert!(told(&mut router, pane));
    assert_eq!(cursor(&router), (0, 0, FillKind::Whole), "the program's");
}

#[test]
fn the_pane_in_focus_draws_its_cursor_solid_and_the_other_draws_a_border() {
    let (mut router, _desk) = on_a_desk();
    router.act(Action::SplitRight);
    assert_eq!(
        kinds(&router),
        [[BORDER], [FillKind::Whole]],
        "the new pane, on the right, has the focus"
    );
    router.act(Action::FocusPaneLeft);
    assert_eq!(kinds(&router), [[FillKind::Whole], [BORDER]]);
    assert!(click(&mut router, IN_THE_RIGHT_PANE));
    assert_eq!(kinds(&router), [[BORDER], [FillKind::Whole]]);
}

// A key typed now goes to the sidebar's search field and to no
// pane, so no pane's cursor is the one typed at.
#[test]
fn while_the_search_field_has_the_keys_no_pane_draws_its_cursor_solid() {
    let (mut router, _desk) = on_a_desk();
    assert!(click(&mut router, ON_THE_SEARCH));
    assert_eq!(kinds(&router), [[BORDER]]);
    assert!(click(&mut router, IN_THE_MAIN_AREA));
    assert_eq!(kinds(&router), [[FillKind::Whole]]);
}

#[test]
fn the_window_losing_the_keyboard_draws_every_cursor_as_a_border_until_it_has_it_again() {
    let (mut router, _desk) = on_a_desk();
    router.act(Action::SplitRight);
    assert!(
        router.given(Input::FocusLost),
        "what is drawn changed: a frame is asked for"
    );
    assert_eq!(kinds(&router), [[BORDER], [BORDER]]);
    assert!(!router.given(Input::FocusLost), "told twice, nothing new");
    assert!(router.given(Input::FocusGained));
    assert_eq!(kinds(&router), [[BORDER], [FillKind::Whole]]);
    assert!(!router.given(Input::FocusGained));
}

// The engine asks the window for a frame when the router says what
// is drawn changed.
#[test]
fn the_engine_asks_for_a_frame_when_the_window_loses_the_keyboard_and_when_it_gains_it() {
    let mut running = running();
    let before = running.window.redraws_asked.get();
    running.engine.input(Input::FocusLost);
    assert_eq!(running.window.redraws_asked.get(), before + 1);
    running.engine.input(Input::FocusLost);
    assert_eq!(running.window.redraws_asked.get(), before + 1, "no change");
    running.engine.input(Input::FocusGained);
    assert_eq!(running.window.redraws_asked.get(), before + 2);
}

// The card's cursor is on the last figure of its size: 96 columns
// by 35 rows in this window, written from column 44 of row 17. It
// is the last of the grid's fills, over the card's own: the default
// theme's cursor is the color of its text, which the card fills
// cells with too, so it is not told by its color here.
#[test]
fn a_test_card_s_cursor_is_on_the_last_figure_of_its_size() {
    for router in [
        flux(),
        noting(WINDOW, Config::default().sidebar, &HalfItsSize).0,
    ] {
        let list = router.drawn();
        let grids: Vec<_> = list
            .items()
            .iter()
            .filter_map(|item| match item {
                Item::CellGrid(grid) => Some(grid),
                Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
            })
            .collect();
        assert_eq!(grids.len(), 1);
        assert_eq!(
            grids[0].fills.last(),
            Some(&Fill::new(17, 50..51, router.theme().ui.cursor))
        );
        let size_line: Vec<&Drawn> = grids[0]
            .rows
            .iter()
            .filter(|row| row.row == 17)
            .flat_map(|row| &row.cells)
            .filter(|cell| cell.column >= 44)
            .collect();
        let said: String = size_line
            .iter()
            .map(|cell| match &cell.text {
                flux_drawlist::CellText::Char(character) => character.to_string(),
                flux_drawlist::CellText::Cluster(cluster) => cluster.to_string(),
            })
            .collect();
        assert_eq!(said, "96x35", "`96 x 35`, less its blanks");
        assert_eq!(
            size_line.last().map(|cell| cell.color),
            Some(router.theme().ui.cursor_text),
            "the figure under the block"
        );
    }
}

// What stands where a shell could not be started is words of
// Flux's own, with no program and no cursor.
#[test]
fn a_pane_that_shows_why_it_has_no_shell_draws_no_cursor() {
    let (shells, record) = crate::fakes::NotingShells::new();
    record.fail("no PTY is left");
    let start = start_with(
        WINDOW,
        Keymap::defaults(),
        Config::default().sidebar,
        Box::new(shells),
    );
    let router = Router::new(start, any_moment());
    assert_eq!(
        router
            .tabs()
            .current_tab()
            .map(Tab::pane_ids)
            .map(|panes| panes.len()),
        Some(1)
    );
    assert_eq!(kinds(&router), [[]]);
}
