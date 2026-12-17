//! The completion menu and the card beside it.

use super::pixels::{HEIGHT, WIDTH, assert_pixel, has_color, ink_in, renderer};
use flux_renderer::{CompletionMenu, InputBar, MenuSide, PopupKind, Renderer};
use flux_types::{Rect, ResolvedTheme, num};

/// Regression for the popup drawing at the window's left edge instead
/// of over the pane that owns it (wrong with the sidebar shown, or in
/// a right-hand split).
#[test]
fn autocomplete_popup_is_drawn_over_its_own_pane() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let metrics = renderer.cell_metrics();
    let (cell_w, cell_h) = (metrics.width, metrics.height);

    // A pane occupying the right half of the window.
    let pane = Rect::new(400.0, 0.0, 400.0, num::f32_from_u32(HEIGHT));
    let bar_y = num::f32_from_u32(HEIGHT) - 3.0 * cell_h;
    renderer.set_input_bars(&[InputBar {
        origin: [pane.x, bar_y],
        width: pane.width,
        text: "cd s".into(),
        cursor: Some((0, 4)),
        paint: Vec::new(),
        suggestion: None,
    }]);
    let cursor_row_y = bar_y + cell_h;
    let anchor_col = 4 + flux_renderer::INPUT_PREFIX_COLS;
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &[
            ("src/".into(), PopupKind::Directory),
            ("scripts/".into(), PopupKind::Directory),
        ],
        selected: 0,
        pane_x: pane.x,
        pane_w: pane.width,
        col: anchor_col,
        row_y: cursor_row_y,
        side: MenuSide::Above,
        count: None,
        band: (0.0, f32::MAX),
        detail: None,
    });
    let (rows, row_h, count) = renderer.autocomplete_rows().expect("the menu");
    let frame = renderer.capture().unwrap();

    // Two rows, standing above the cursor's row, their left edge at
    // the cursor's column inside the pane.
    assert_eq!(count, 2);
    assert!((rows.x - (pane.x + num::f32_from_usize(anchor_col) * cell_w)).abs() <= 1.0);
    assert!(rows.y + rows.height <= cursor_row_y);
    assert!(rows.y + rows.height > cursor_row_y - cell_h);
    let sample_x = rows.x + rows.width - 8.0;
    let (lit_y, plain_y) = (rows.y + row_h * 0.5, rows.y + row_h * 1.5);
    // Where the popup used to be drawn: the same column measured from
    // the window's left edge.
    let old_x = num::f32_from_usize(anchor_col) * cell_w + cell_w * 0.5;
    for (x, y, color, what) in [
        // The end of each row, past its words: the lit one and the plain.
        (sample_x, lit_y, theme.ui.popup_selected_bg, "selected row"),
        (sample_x, plain_y, theme.ui.popup_bg, "second row"),
        // Nothing may be there now.
        (old_x, lit_y, theme.background, "left pane stays clear"),
        // It is a card and no wider: nothing but its shadow beside it,
        // and the pane's own color well clear of it.
        (
            rows.x + rows.width + 120.0,
            lit_y,
            theme.background,
            "right of the card",
        ),
    ] {
        assert_pixel(&frame, x, y, color, what);
    }
}

/// An input bar along the foot of the window with `cd ` typed in
/// it. Says where the completion menu for it is anchored: the
/// cursor's column, and the top of its row.
fn bar_to_complete_in(renderer: &mut Renderer) -> (usize, f32) {
    let cell_h = renderer.cell_metrics().height;
    let bar_y = num::f32_from_u32(HEIGHT) - 3.0 * cell_h;
    renderer.set_input_bars(&[InputBar {
        origin: [0.0, bar_y],
        width: num::f32_from_u32(WIDTH),
        text: "cd ".into(),
        cursor: Some((0, 3)),
        paint: Vec::new(),
        suggestion: None,
    }]);
    (3 + flux_renderer::INPUT_PREFIX_COLS, bar_y + cell_h)
}

/// What a card says of a folder: its path and three facts.
fn about_a_folder() -> flux_renderer::MenuDetail {
    flux_renderer::MenuDetail {
        path: "plans/laravel-rust/".into(),
        facts: vec!["Directory · 12 items".into(), "Changed 2 days ago".into()],
        mode: Some("rwxr-xr-x".into()),
    }
}

/// Show a menu of four names, one of each kind but the last, with
/// the second lit and a card about it.
fn show_a_menu_of_kinds(renderer: &mut Renderer, anchor_col: usize, cursor_row_y: f32) {
    let detail = about_a_folder();
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &[
            ("audits/".into(), PopupKind::Directory),
            ("laravel-rust/".into(), PopupKind::Directory),
            ("plan-2026-10-22.md".into(), PopupKind::File),
            ("current".into(), PopupKind::Symlink),
        ],
        selected: 1,
        pane_x: 0.0,
        pane_w: num::f32_from_u32(WIDTH),
        col: anchor_col,
        row_y: cursor_row_y,
        side: MenuSide::Above,
        count: None,
        band: (0.0, f32::MAX),
        detail: Some(&detail),
    });
}

/// With no card asked for none is drawn, and a hidden menu has no
/// rows.
fn assert_the_card_and_the_menu_go_away(
    renderer: &mut Renderer,
    anchor_col: usize,
    cursor_row_y: f32,
) {
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &[("audits/".into(), PopupKind::Directory)],
        selected: 0,
        pane_x: 0.0,
        pane_w: num::f32_from_u32(WIDTH),
        col: anchor_col,
        row_y: cursor_row_y,
        side: MenuSide::Above,
        count: None,
        band: (0.0, f32::MAX),
        detail: None,
    });
    assert_eq!(renderer.autocomplete_detail_rect(), None);
    renderer.hide_autocomplete_popup();
    assert_eq!(renderer.autocomplete_rows(), None);
}

/// Each row carries an icon in its kind's color, the name, and the
/// kind in words. With `FLUX_SNAPSHOT_DIR` set the frame is also
/// saved for a look by eye.
#[test]
fn autocomplete_popup_rows_show_an_icon_per_kind() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    let (anchor_col, cursor_row_y) = bar_to_complete_in(&mut renderer);
    show_a_menu_of_kinds(&mut renderer, anchor_col, cursor_row_y);
    let (rows, row_h, count) = renderer.autocomplete_rows().expect("the menu");
    let card = renderer.autocomplete_detail_rect().expect("its card");
    let frame = renderer.capture().unwrap();
    if let Some(dir) = std::env::var_os("FLUX_SNAPSHOT_DIR") {
        let path = std::path::PathBuf::from(dir).join("popup-kinds.png");
        frame.write_png(&path).unwrap();
    }
    assert_eq!(count, 4);

    // The first part of each row holds its icon, then its name.
    let lead = |row: usize| {
        [
            rows.x + 6.0,
            rows.y + num::f32_from_usize(row) * row_h + 2.0,
        ]
    };
    let lead_size = [rows.width * 0.5, row_h - 4.0];
    for (row, bg, ink) in [
        (0, ui.popup_bg, ui.popup_directory),
        (1, ui.popup_selected_bg, ui.popup_selected_text),
        (2, ui.popup_bg, ui.popup_file),
        (3, ui.popup_bg, ui.popup_symlink),
    ] {
        assert!(
            ink_in(&frame, lead(row), lead_size, bg),
            "row {row}: an icon and a name"
        );
        assert!(
            has_color(&frame, lead(row), lead_size, ink),
            "row {row}: in its kind's color"
        );
    }
    // The card is beside the menu, ends no lower than it, and has
    // words in it.
    assert!(card.x >= rows.x + rows.width);
    assert!(card.y + card.height <= rows.y + rows.height + 8.0);
    assert!(ink_in(
        &frame,
        [card.x + 6.0, card.y + 6.0],
        [card.width - 12.0, card.height - 12.0],
        ui.popup_bg
    ));

    assert_the_card_and_the_menu_go_away(&mut renderer, anchor_col, cursor_row_y);
}

/// Regression (review): in a narrow split the popup kept its full
/// width and drew over the neighboring pane. It now stops inside its
/// own pane and cuts the name.
#[test]
fn autocomplete_popup_stays_inside_a_narrow_pane() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let metrics = renderer.cell_metrics();
    let (cell_w, cell_h) = (metrics.width, metrics.height);

    // A left-hand pane 30 cells wide; the rest belongs to a neighbor.
    let pane_w = 30.0 * cell_w + 1.0;
    let bar_y = num::f32_from_u32(HEIGHT) - 3.0 * cell_h;
    renderer.set_input_bars(&[InputBar {
        origin: [0.0, bar_y],
        width: pane_w,
        text: "cd ".into(),
        cursor: Some((0, 3)),
        paint: Vec::new(),
        suggestion: None,
    }]);
    let cursor_row_y = bar_y + cell_h;
    let name = "a-directory-with-a-very-long-name-indeed/";
    let show = |renderer: &mut Renderer, width: f32| {
        renderer.set_autocomplete_popup(&CompletionMenu {
            candidates: &[(name.into(), PopupKind::Directory)],
            selected: 0,
            pane_x: 0.0,
            pane_w: width,
            col: 3 + flux_renderer::INPUT_PREFIX_COLS,
            row_y: cursor_row_y,
            side: MenuSide::Above,
            count: None,
            band: (0.0, f32::MAX),
            detail: None,
        });
    };
    show(&mut renderer, pane_w);
    let (rows, row_h, _) = renderer.autocomplete_rows().expect("the menu");
    let frame = renderer.capture().unwrap();

    let ui = theme.ui;
    // The card is inside the pane, edge to edge of what it has.
    assert!(rows.x >= 0.0 && rows.x + rows.width <= pane_w);
    assert!(rows.width > pane_w * 0.8, "it uses the room: {rows:?}");
    assert_pixel(
        &frame,
        // Inside the lit row's end, past the last word.
        rows.x + rows.width - 8.0,
        rows.y + row_h * 0.5,
        ui.popup_selected_bg,
        "row end",
    );
    // Well clear of its shadow, the neighbor is untouched.
    assert!(
        !has_color(
            &frame,
            [pane_w + 2.0, rows.y],
            [10.0 * cell_w, row_h],
            ui.popup_selected_bg
        ),
        "nothing of the row is drawn over the neighboring pane"
    );

    // A pane too narrow for an icon and one letter: no menu at all.
    show(&mut renderer, 40.0);
    assert_eq!(renderer.autocomplete_rows(), None);
}

/// A menu of two names below the cursor's row at `row_y`, with a
/// card taller than it is.
fn show_a_short_menu_below(renderer: &mut Renderer, row_y: f32) {
    let detail = about_a_folder();
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &[
            ("audits/".into(), PopupKind::Directory),
            ("laravel-rust/".into(), PopupKind::Directory),
        ],
        selected: 1,
        pane_x: 0.0,
        pane_w: num::f32_from_u32(WIDTH),
        col: 4,
        row_y,
        side: MenuSide::Below,
        count: None,
        band: (0.0, num::f32_from_u32(HEIGHT)),
        detail: Some(&detail),
    });
}

/// Beside a menu below the cursor's row the card starts where the
/// menu does, under the line being typed. (It used to end where the
/// menu ends, as beside a menu above: taller than a menu of two
/// rows, it reached up over the line.) Where it would run off the
/// bottom of the window it is not drawn.
#[test]
fn the_card_beside_a_menu_below_stays_under_the_line_typed() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let cell_h = renderer.cell_metrics().height;
    let row_y = 100.0;
    show_a_short_menu_below(&mut renderer, row_y);
    let menu = renderer.autocomplete_rect().expect("the menu");
    let card = renderer.autocomplete_detail_rect().expect("its card");
    assert!(menu.y >= row_y + cell_h, "the menu is under the line");
    assert!(card.height > menu.height, "a card taller than the menu");
    assert!(
        (card.y - menu.y).abs() < 0.5,
        "the card starts with the menu: {card:?} beside {menu:?}"
    );

    // The menu just fits above the bottom of the window; the card
    // would not.
    let low = num::f32_from_u32(HEIGHT) - menu.height - (menu.y - row_y) - 1.0;
    show_a_short_menu_below(&mut renderer, low);
    let menu = renderer.autocomplete_rect().expect("the menu");
    assert!(menu.y + menu.height <= num::f32_from_u32(HEIGHT));
    assert_eq!(renderer.autocomplete_detail_rect(), None);
}

/// The card beside a menu above the cursor's row stays between the
/// top it is given and the menu's bottom, which is where the line
/// being typed starts. One too tall for that is not drawn: it used
/// to be pushed down from the window's top, over the line.
#[test]
fn a_card_with_no_room_over_the_line_typed_is_not_drawn() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let show = |renderer: &mut Renderer, row_y: f32, top: f32| {
        let detail = about_a_folder();
        renderer.set_autocomplete_popup(&CompletionMenu {
            candidates: &[("audits/".into(), PopupKind::Directory)],
            selected: 0,
            pane_x: 0.0,
            pane_w: num::f32_from_u32(WIDTH),
            col: 4,
            row_y,
            side: MenuSide::Above,
            count: None,
            band: (top, num::f32_from_u32(HEIGHT)),
            detail: Some(&detail),
        });
    };
    // Room over the line: the card ends where the one-row menu ends.
    show(&mut renderer, 400.0, 0.0);
    let menu = renderer.autocomplete_rect().expect("the menu");
    let card = renderer.autocomplete_detail_rect().expect("its card");
    assert!(card.height > menu.height, "a card taller than the menu");
    assert!(card.y + card.height <= menu.y + menu.height + 0.5);
    // The same place in a pane that starts just over the menu: the
    // card would start above the pane.
    show(&mut renderer, 400.0, menu.y - 4.0);
    assert!(renderer.autocomplete_rect().is_some());
    assert_eq!(renderer.autocomplete_detail_rect(), None);
    // Near the top of the window: no room over the line at all.
    show(&mut renderer, menu.height + 20.0, 0.0);
    let menu = renderer.autocomplete_rect().expect("the menu");
    if let Some(card) = renderer.autocomplete_detail_rect() {
        panic!("{card:?} beside {menu:?} lies over the line being typed");
    }
}

/// A menu of one row out of several says so in the row itself: it
/// has no room for a line under it.
#[test]
fn a_menu_of_one_row_of_many_is_no_taller_for_saying_so() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let mut show = |count| {
        renderer.set_autocomplete_popup(&CompletionMenu {
            candidates: &[("audits/".into(), PopupKind::Directory)],
            selected: 0,
            pane_x: 0.0,
            pane_w: num::f32_from_u32(WIDTH),
            col: 4,
            row_y: 300.0,
            side: MenuSide::Above,
            count,
            band: (0.0, num::f32_from_u32(HEIGHT)),
            detail: None,
        });
        renderer.autocomplete_rect().expect("the menu")
    };
    let alone = show(None);
    let of_many = show(Some((3, 12)));
    assert!((alone.height - of_many.height).abs() < 0.5, "as tall");
    assert!(of_many.width > alone.width, "wider by what it says");
}
