//! Numbers out of range in a config, and what replaces them.

use super::*;

/// A config to fall back on that differs from the shipped one in
/// every number `usable_or` checks.
fn unlike_shipped() -> FluxConfig {
    let mut fallback = shipped();
    fallback.font.size = 17.0;
    fallback.font.line_height = 1.5;
    fallback.window.padding_horizontal = 3.0;
    fallback.window.padding_vertical = 5.0;
    fallback.sidebar.width = 333.0;
    fallback.ui.font_size = 15.0;
    fallback.scrollback.lines = 77;
    fallback.window.width = 900;
    fallback.window.height = 700;
    fallback
}

/// The ends of each range are themselves usable; one step past
/// either end is not, and the fallback's value is kept — the
/// fallback handed in, not the shipped default.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a number in range is kept as given and a refused one gives the fallback's own number, bit for bit"
)]
fn each_number_is_kept_within_its_range_and_refused_outside_it() {
    type Field = fn(&mut FluxConfig) -> &mut f32;
    let fallback = unlike_shipped();

    let floats: [(&str, Field, (f32, f32)); 6] = [
        ("[font] size", |c| &mut c.font.size, FONT_SIZE),
        (
            "[font] line_height",
            |c| &mut c.font.line_height,
            LINE_HEIGHT,
        ),
        (
            "[window] padding_horizontal",
            |c| &mut c.window.padding_horizontal,
            PADDING,
        ),
        (
            "[window] padding_vertical",
            |c| &mut c.window.padding_vertical,
            PADDING,
        ),
        ("[sidebar] width", |c| &mut c.sidebar.width, SIDEBAR_WIDTH),
        (
            "[ui] font_size",
            |c| &mut c.ui.font_size,
            UI_FONT_SIZE_RANGE,
        ),
    ];
    for (what, field, (least, most)) in floats {
        for edge in [least, most] {
            let mut config = shipped();
            *field(&mut config) = edge;
            let (mut usable, refused) = config.usable_or(&fallback);
            assert!(refused.is_empty(), "{what} = {edge}: {refused:?}");
            assert_eq!(*field(&mut usable), edge);
        }
        for bad in [least - 0.01, most + 0.01, f32::NAN, f32::INFINITY] {
            let mut config = shipped();
            *field(&mut config) = bad;
            let (mut usable, refused) = config.usable_or(&fallback);
            assert_eq!(refused.len(), 1, "{what} = {bad}");
            assert!(refused[0].starts_with(what), "{refused:?}");
            let kept = *field(&mut fallback.clone());
            assert_eq!(*field(&mut usable), kept, "{what} = {bad}");
        }
    }
}

/// As for the numbers with a range: the longest scrollback is
/// usable, one line more is not, and the fallback's is kept.
#[test]
fn scrollback_is_kept_up_to_its_most_and_refused_past_it() {
    let fallback = unlike_shipped();
    let mut config = shipped();
    config.scrollback.lines = SCROLLBACK_MOST;
    assert!(config.usable_or(&fallback).1.is_empty());
    config.scrollback.lines = SCROLLBACK_MOST + 1;
    let (usable, refused) = config.usable_or(&fallback);
    assert!(refused[0].starts_with("[scrollback] lines"), "{refused:?}");
    assert_eq!(usable.scrollback.lines, 77);
}

/// As for the numbers with a range: a window side at either end
/// is usable, one past is not, and the fallback's is kept.
#[test]
fn a_window_side_is_kept_within_its_range_and_refused_outside_it() {
    let fallback = unlike_shipped();
    for (width, height, bad) in [
        (WINDOW_SIDE.0, WINDOW_SIDE.1, 0),
        (0, 800, 1),
        (1200, 4_000_000_000, 1),
        (WINDOW_SIDE.0 - 1, WINDOW_SIDE.1 + 1, 2),
    ] {
        let mut config = shipped();
        config.window.width = width;
        config.window.height = height;
        let (usable, refused) = config.usable_or(&fallback);
        assert_eq!(refused.len(), bad, "{width}x{height}: {refused:?}");
        if bad == 2 {
            assert_eq!((usable.window.width, usable.window.height), (900, 700));
        }
    }
}

/// `look` is reached only with a style `usable_or` let through. One
/// that got there unchecked draws a block, and the log says what it
/// was: not a silent default.
#[test]
fn a_cursor_style_that_was_never_checked_is_logged_and_drawn_as_a_block() {
    use flux_renderer::CursorStyle;
    use flux_testlog::{at, logged};
    let mut cursor = shipped().cursor;
    for (style, look) in [
        ("block", CursorStyle::Block),
        ("underline", CursorStyle::Underline),
    ] {
        cursor.style = style.into();
        let (drawn, log) = logged(|| cursor.look());
        assert_eq!(drawn, look);
        assert!(log.is_empty(), "{log:?}");
    }
    cursor.style = "beam".into();
    let (drawn, log) = logged(|| cursor.look());
    assert_eq!(drawn, CursorStyle::Block);
    assert_eq!(
        at(&log, log::Level::Error),
        [
            "the cursor style is \"beam\", neither \"block\" nor \"underline\", and was not refused when the config was read; a block is drawn"
        ]
    );
}

/// Each of the three words for `confirm_quit` is kept; any other is
/// refused and the fallback's kept, with a line saying so.
#[test]
fn a_confirm_quit_that_is_not_one_of_the_three_is_refused() {
    let mut fallback = shipped();
    fallback.window.confirm_quit = "always".into();
    for word in ["running", "always", "never"] {
        let mut config = shipped();
        config.window.confirm_quit = word.into();
        let (usable, refused) = config.usable_or(&fallback);
        assert_eq!(usable.window.confirm_quit, word);
        assert!(refused.is_empty(), "{refused:?}");
    }
    let mut config = shipped();
    config.window.confirm_quit = "sometimes".into();
    let (usable, refused) = config.usable_or(&fallback);
    assert_eq!(usable.window.confirm_quit, "always");
    assert_eq!(
        refused,
        [
            "[window] confirm_quit = \"sometimes\" is none of \"running\", \"always\", \"never\"; keeping \"always\""
        ]
    );
}

/// A config written before the key existed asks while a command is
/// running. A word that was never checked does the same, and the log
/// says what it was: not a silent default.
#[test]
fn a_confirm_quit_that_is_missing_or_was_never_checked_asks_while_running() {
    use crate::config::ConfirmQuit;
    use flux_testlog::{at, logged};
    let without = include_str!("../../../../../resources/default-config.toml")
        .replace("confirm_quit = \"running\"", "");
    assert!(!without.contains("confirm_quit ="));
    let old = FluxConfig::from_str_for_test(&without).unwrap();
    assert_eq!(old.window.confirm_quit(), ConfirmQuit::Running);

    let mut window = shipped().window;
    for (word, when) in [
        ("running", ConfirmQuit::Running),
        ("always", ConfirmQuit::Always),
        ("never", ConfirmQuit::Never),
    ] {
        window.confirm_quit = word.into();
        let (read, log) = logged(|| window.confirm_quit());
        assert_eq!(read, when);
        assert!(log.is_empty(), "{log:?}");
    }
    window.confirm_quit = "sometimes".into();
    let (read, log) = logged(|| window.confirm_quit());
    assert_eq!(read, ConfirmQuit::Running);
    assert_eq!(at(&log, log::Level::Error).len(), 1, "{log:?}");
}
