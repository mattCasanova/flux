//! A block's menu and what happens around it: its block gone, other
//! popups, keys, the shell's exit and focus loss. Each test names the
//! wrong build it fails on.

use flux_renderer::OverlayHit;
use flux_types::num;
use winit::event::WindowEvent;
use winit::keyboard::NamedKey;

use crate::app::PopupState;
use crate::keys::Action;

use super::block_menu::ran;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// The full reset the program may send (RIS): every block goes.
const RESET: &[u8] = b"\x1bc";

/// What a program sends to wipe the pane and run `line` again at once,
/// as one read: the reset, a prompt, `line` run and printing `output`,
/// and a new prompt. The new block starts on the row the first block
/// of the pane had.
fn wiped_and_ran(line: &str, output: &[&str]) -> Vec<u8> {
    let mut bytes = [RESET, PROMPT, format!("{line}\r\n").as_bytes(), RUNNING].concat();
    for row in output {
        bytes.extend(format!("{row}\r\n").as_bytes());
    }
    [bytes, finished(0), PROMPT.to_vec()].concat()
}

/// Open the menu of `line`'s block by a right press on its header.
fn right_press_on(t: &mut TestApp, line: &str) {
    t.hover_block(line);
    let at = t.app.mouse.last_cursor_pos;
    t.right_click(at.x, at.y);
    assert_eq!(t.block_menu(), Some("point"), "the menu opened");
}

/// The program wipes the pane (a full reset) while the menu is open,
/// and a new block comes on the row the old one had, in the same read:
/// the menu closes at once, from its dots and from a right press.
/// Wrong builds: a block held by its row alone (the new block taken
/// for the old); a menu that stays open on nothing.
#[test]
fn a_menu_closes_when_its_block_is_wiped_and_another_takes_its_row() {
    let Some(mut t) = TestApp::new() else { return };
    for open in [TestApp::press_dots, right_press_on] {
        ran(&mut t, 0, "echo old", &["old"]);
        let row = t.row_of("$ echo old");
        open(&mut t, "echo old");
        t.feed(0, &wiped_and_ran("echo new", &["new"]));
        assert_eq!(
            t.row_of("$ echo new"),
            row,
            "the new block is on the old row"
        );
        assert!(!t.popup_up(), "the menu closed");
        t.key(NamedKey::Enter);
        assert_eq!(t.copied(), Vec::<String>::new());
        t.feed(0, RESET);
        t.feed(0, PROMPT);
    }
}

/// When the block goes between two reads of the panes (output read
/// and not yet shown), and a new block takes its row, a pick copies
/// nothing and says the block is gone. Wrong builds: a pick that
/// copies what is on the block's row now; a block held by its row
/// alone.
#[test]
fn a_pick_of_a_block_gone_copies_nothing_and_says_so() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo old", &["old"]);
    let row = t.row_of("$ echo old");
    t.press_dots("echo old");
    let now = t.app.now();
    let terminal = &mut t.app.term.pane_mut().unwrap().terminal;
    terminal.process_bytes(&wiped_and_ran("echo new", &["new"]), now);
    t.key(NamedKey::Enter);
    assert_eq!(
        t.row_of("$ echo new"),
        row,
        "the new block is on the old row"
    );
    assert_eq!(
        (t.copied(), t.popup_up(), t.notice_text()),
        (vec![], false, "that block is gone".into())
    );
}

/// A change of the window's size closes the menu: the block's rows
/// may have moved. So does a change of its height alone, which leaves
/// the block held (its width, and so its rows' numbers, are as they
/// were). Nothing is copied. Wrong build: a menu left open on rows that
/// moved.
#[test]
fn a_change_of_size_closes_the_menu() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one"]);
    for (width, height) in [(1200, 1000), (1600, 800)] {
        for open in [TestApp::press_dots, right_press_on] {
            open(&mut t, "echo one");
            t.app.handle_resize(width, height);
            assert!(!t.popup_up(), "the menu closed at {width}x{height}");
            t.app.handle_resize(1600, 1000);
        }
    }
    assert_eq!(t.copied(), Vec::<String>::new());
}

/// The shell of the tab in front exits with the block's menu open: the
/// tab closes, the other comes to the front, and the menu closes.
/// Wrong build: a menu left open over another tab.
#[test]
fn the_shells_exit_closes_the_menu() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    ran(&mut t, 1, "echo one", &["one"]);
    t.press_dots("echo one");
    t.exit(1);
    assert_eq!((t.tabs(), t.popup_up()), (1, false));
}

/// With a block's menu open, the keys of the pane and of the blocks do
/// nothing: nothing is cleared, copied, put in the box, sent, picked
/// out or opened, and the menu stays. Wrong build: keys that reach the
/// pane under the menu.
#[test]
fn keys_do_nothing_while_a_blocks_menu_is_open() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one"]);
    let written = t.written(0);
    t.press_dots("echo one");
    for action in [
        Action::ClearPane,
        Action::RerunBlock,
        Action::CopyBlockOutput,
        Action::Copy,
        Action::PrevBlock,
        Action::NewTab,
        Action::Find,
    ] {
        t.act(action);
        assert_eq!(t.block_menu(), Some("dots"), "{action:?}");
    }
    t.type_text("x");
    let picked = t.app.term.terminal().unwrap().has_block_selection();
    assert_eq!(
        (
            t.copied(),
            t.input(),
            t.written(0),
            picked,
            t.tabs(),
            t.panes()
        ),
        (vec![], String::new(), written, false, 1, 1)
    );
    assert!(t.row_of("$ echo one") < t.app.term.terminal().unwrap().rows());
}

/// Focus loss closes the block's menu; the palette, opened from inside
/// it by its own key, takes its place and is left up by focus loss.
/// Wrong builds: a menu left open when the window loses the focus; a
/// palette closed by it.
#[test]
fn focus_loss_closes_the_menu_and_leaves_the_palette() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one"]);
    t.press_dots("echo one");
    t.app.on_window_event(WindowEvent::Focused(false));
    let menu_after = t.popup_up();
    t.app.on_window_event(WindowEvent::Focused(true));
    t.press_dots("echo one");
    t.act(Action::CommandPalette);
    let palette = matches!(t.app.overlays.popup, PopupState::Palette);
    t.app.on_window_event(WindowEvent::Focused(false));
    assert_eq!(
        (
            menu_after,
            palette,
            matches!(t.app.overlays.popup, PopupState::Palette)
        ),
        (false, true, true)
    );
}

/// Never two popups: from inside the block's menu the palette's, the
/// cheat sheet's and the theme picker's keys open theirs in its place;
/// a press on the plus closes it and opens nothing. The other way, a
/// right press on a block closes the palette or the plus's menu and
/// opens nothing, and puts the find bar away as the block's menu
/// opens. Wrong builds: a menu left open under another popup; a press
/// that closes a popup and goes on to open the menu.
#[test]
fn never_two_popups_either_way() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one"]);
    for action in [
        Action::CommandPalette,
        Action::ShowShortcuts,
        Action::PickTheme,
    ] {
        t.press_dots("echo one");
        t.act(action);
        assert!(
            t.app.overlays.modal_open() && t.block_menu().is_none(),
            "{action:?}"
        );
        t.key(NamedKey::Escape);
    }
    t.press_dots("echo one");
    t.past_a_double_click();
    t.click_plus();
    assert!(
        !t.popup_up(),
        "the press on the plus closed the menu and opened nothing"
    );

    for open in [
        |t: &mut TestApp| t.act(Action::CommandPalette),
        TestApp::click_plus,
    ] {
        open(&mut t);
        assert!(t.popup_up());
        t.past_a_double_click();
        let row = t.row_of("one");
        let cols = t.app.term.terminal().unwrap().cols();
        let (x, y) = t.cell_center(row, cols - 3);
        let renderer = t.app.view.renderer.as_ref().unwrap();
        let hit = renderer.overlay_hit(num::f32_from_f64(x), num::f32_from_f64(y));
        assert_eq!(hit, OverlayHit::Outside, "the press is off the popup");
        t.right_click(x, y);
        assert!(
            !t.popup_up(),
            "the press closed the popup and opened nothing"
        );
    }
    t.act(Action::Find);
    t.type_text("one");
    assert!(t.app.term.terminal().unwrap().search_active());
    let row = t.row_of("one");
    let (x, y) = t.cell_center(row, 1);
    t.right_click(x, y);
    let searching = t.app.term.terminal().unwrap().search_active();
    assert_eq!(
        (t.block_menu(), searching),
        (Some("point"), false),
        "the find bar put away"
    );
}

/// While a name is typed in the sidebar, no block is hovered, and a
/// press on a block's dots or a right press on a block is the naming's:
/// it keeps the name and opens nothing. Wrong builds: the dots shown
/// under the field; a press that opens a block's menu.
#[test]
fn while_a_name_is_typed_no_block_offers_a_menu() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one"]);
    t.hover_block("echo one");
    let (x, y) = t.dots_center();
    t.rename(Action::RenameTab);
    let dots_while_naming = t.dots();
    t.type_text("api");
    t.right_click(x, y);
    let after_right = (t.popup_up(), t.app.sidebar.is_naming());
    t.rename(Action::RenameTab);
    t.move_to(x, y);
    t.click(x, y);
    assert_eq!(
        (
            dots_while_naming,
            after_right,
            t.popup_up(),
            t.app.sidebar.is_naming()
        ),
        (None, (false, false), false, false)
    );
}
