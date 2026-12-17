//! What a press on a divider's gap takes, and what it does not: what
//! lies over the gap wins, and a drag begun elsewhere stays what it
//! was. A program that took the mouse hears nothing of a divider.

use flux_types::Point;
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::CursorIcon;

use crate::app::PopupState;
use crate::keys::Action;

use super::scratch::Scratch;
use super::shared::{fill_scrollback, split_app};
use super::test_app::{PROMPT, RUNNING, TestApp};

impl TestApp {
    /// Whether the gap of a divider lies under (`x`, `y`), whatever
    /// lies over it.
    fn gap_under(&self, x: f64, y: f64) -> bool {
        let at = Point::new(num(x), num(y));
        let tab = self.app.term.mux.focused_tab().unwrap();
        tab.divider_at(at).is_some()
    }

    /// A press at (`x`, `y`) and its release: whether it took a
    /// divider.
    fn press_takes_a_divider(&mut self, x: f64, y: f64) -> bool {
        self.move_to(x, y);
        self.mouse_down();
        let held = self.held();
        self.mouse_up();
        held
    }
}

const fn num(x: f64) -> f32 {
    flux_types::num::f32_from_f64(x)
}

/// The right pane runs a program that takes the mouse and hears every
/// move. A press on the gap, a drag past the limit over the program's
/// cells and the release there send it nothing, Shift held or not.
/// Its first column, the first pixel past the gap, is its own: a
/// press there is sent. And a move with no button held is reported,
/// so the program does listen.
#[test]
fn a_program_with_the_mouse_never_hears_of_a_divider_drag() {
    for shift in [ModifiersState::empty(), ModifiersState::SHIFT] {
        let Some(mut t) = split_app() else { return };
        t.feed(1, RUNNING);
        t.feed(1, b"\x1b[?1049h\x1b[?1003h\x1b[?1006h");
        let press = t.on_gap(0);
        t.move_to_point(press);
        let heard = t.written(1);
        t.app.modifiers = shift;
        t.mouse_down();
        t.app.modifiers = ModifiersState::empty();
        assert!(t.held(), "{shift:?}");
        t.move_to(1_500.0, press.1);
        t.move_to(1_450.0, press.1 + 30.0);
        assert!(
            t.app
                .term
                .leaf_at_pixel(t.app.mouse.last_cursor_pos)
                .is_some()
        );
        t.mouse_up();
        assert_eq!(t.written(1), heard, "{shift:?}");

        let gap = t.gap(0);
        t.move_to(f64::from(gap.x + gap.width), press.1);
        let hover = t.written(1);
        assert!(hover.len() > heard.len(), "no move was reported");
        t.mouse_down();
        assert!(!t.held());
        assert!(t.written(1).len() > hover.len(), "the press was not sent");
        t.mouse_up();
    }
}

/// A drag begun in a pane stays that drag across a gap and back: no
/// divider moves, and none is offered on the way. Forwarded to a
/// program, it is reported to it; at a prompt, it selects text.
#[test]
fn a_drag_begun_in_a_pane_does_not_take_a_divider_it_crosses() {
    for program in [true, false] {
        let Some(mut t) = split_app() else { return };
        fill_scrollback(&mut t, 1);
        if program {
            t.feed(1, RUNNING);
            t.feed(1, b"\x1b[?1049h\x1b[?1002h\x1b[?1006h");
        }
        let gap = t.gap(0);
        let heard = t.written(1);
        let (x, y) = t.in_pane();
        let on_gap = t.on_gap(0);
        t.move_to(x, y);
        t.mouse_down();
        t.move_to(on_gap.0, y);
        assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
        t.move_to(on_gap.0 - 200.0, y);
        t.move_to(x, y + 40.0);
        t.mouse_up();
        assert_eq!(t.gap(0), gap);
        if program {
            let sent = t.written(1);
            assert!(sent.len() > heard.len() && sent.ends_with('m'), "{sent:?}");
        } else {
            assert!(t.app.term.terminal().unwrap().has_selection());
        }
    }
}

/// With no padding beside the sidebar, the gap of a stacked split
/// starts at the sidebar's edge. Within the edge's reach the edge has
/// the pointer and the press; past it, the divider has them.
#[test]
fn the_sidebars_edge_wins_where_a_divider_reaches_it() {
    let Some(mut t) = TestApp::bare_with(|config| config.window.padding_horizontal = 0.0) else {
        return;
    };
    t.app.new_tab();
    t.feed(0, PROMPT);
    t.act(Action::SplitDown);
    let edge = f64::from(t.app.sidebar_width_px());
    let y = t.on_gap(0).1;
    assert!(
        (f64::from(t.gap(0).x) - edge).abs() < 0.5,
        "the gap starts at the edge"
    );
    t.move_to(edge + 1.0, y);
    assert_eq!(t.app.mouse.pointer, CursorIcon::ColResize);
    t.mouse_down();
    assert!(t.app.mouse.sidebar_drag().is_some() && !t.held());
    t.mouse_up();
    let past = edge + 1.0 + 4.0 * f64::from(t.app.view.screen.scale);
    t.move_to(past, y);
    assert_eq!(t.app.mouse.pointer, CursorIcon::RowResize);
    assert!(t.press_takes_a_divider(past, y));
}

/// An open rail lies over the panes and the gaps in them: on it the
/// pointer is the arrow and a press is the rail's.
#[test]
fn an_open_rail_covers_the_divider_under_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitDown);
    let (_, full, _) = t.open_rail();
    let (x, y) = (full - 10.0, t.on_gap(0).1);
    assert!(
        t.gap_under(x, y) && t.app.on_sidebar(x, y),
        "the rail is over the gap"
    );
    t.move_to(x, y);
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
    assert!(!t.press_takes_a_divider(x, y));
}

/// The completion menu's card in the left pane can lie across the gap
/// beside it (it may reach to the window's right). There the pointer
/// is the arrow and a press is the menu's; on the gap clear of it, the
/// divider has both.
#[test]
fn the_completion_menu_wins_where_it_covers_a_gap() {
    let scratch = Scratch::new("divider-menu");
    let Some(mut t) = split_app() else { return };
    assert!(t.app.focus_pane_direction(-1, 0), "to the left pane");
    let dir = scratch.folder("names");
    for i in 0..12 {
        scratch.folder(&format!("names/entry-with-a-long-name-{i:02}"));
    }
    t.cd(0, &dir);
    t.type_text("cd e");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let card = renderer.autocomplete_detail_rect().expect("the card");
    let gap = t.gap(0);
    let (x, y) = (card.x.max(gap.x) + 2.0, card.y + card.height * 0.5);
    let on_both = x < card.x + card.width && x < gap.x + gap.width;
    assert!(on_both, "{card:?} misses {gap:?}");
    let (x, y) = (f64::from(x), f64::from(y));
    assert!(t.gap_under(x, y), "the card is not over the gap");
    t.move_to(x, y);
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
    assert!(!t.press_takes_a_divider(x, y));
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    let clear = f64::from(gap.y + gap.height) - 10.0;
    assert!(
        clear > f64::from(card.y + card.height),
        "no room below the card"
    );
    t.move_to(x, clear);
    assert_eq!(t.app.mouse.pointer, CursorIcon::ColResize);
    assert!(t.press_takes_a_divider(x, clear));
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
}

/// Where a press has just changed what lies under a still pointer,
/// the gap there offers nothing: the arrow, and a press that takes no
/// divider. Moved away and back, it is offered again. The clock is
/// held still: the guard lasts a double-click's time, and "just" is
/// no time at all, however slow the machine.
#[test]
fn a_guarded_pointer_is_offered_no_divider() {
    let Some(mut t) = split_app() else { return };
    t.stop_clock();
    let (x, y) = t.on_gap(0);
    t.move_to(x, y);
    t.app.guard_pointer();
    t.move_to(x + 2.0, y);
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
    assert!(!t.press_takes_a_divider(x + 2.0, y));
    let (away_x, away_y) = t.in_pane();
    t.move_to(away_x, away_y);
    t.move_to(x, y);
    assert_eq!(t.app.mouse.pointer, CursorIcon::ColResize);
    assert!(t.press_takes_a_divider(x, y));
}

/// Zoomed, there is no gap: where it was the pointer is the arrow,
/// and a press there is a press in the pane, which selects. Unzoomed,
/// a press there takes the divider again.
#[test]
fn a_zoomed_tab_offers_no_divider() {
    let Some(mut t) = split_app() else { return };
    fill_scrollback(&mut t, 1);
    let (x, y) = t.on_gap(0);
    t.act(Action::ZoomPane);
    t.move_to(x, y);
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
    t.mouse_down();
    assert!(!t.held() && t.app.mouse.dragging());
    t.move_to(x + 200.0, y);
    t.mouse_up();
    assert!(t.app.term.terminal().unwrap().has_selection());
    t.act(Action::ZoomPane);
    assert!(t.press_takes_a_divider(x, y));
}
