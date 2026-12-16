//! What a cell is drawn as: bright bold, reversed colors, and the
//! links found in the text.

use flux_types::Color;

use super::*;

/// Bold text is drawn in the bright variant of its color, as iTerm
/// and Terminal.app draw it — where the color has one, and unless the
/// theme says not to.
#[test]
fn bold_text_takes_the_bright_color_when_the_theme_asks() {
    let theme = ResolvedTheme::default();
    assert!(theme.bold_is_bright, "on unless turned off");
    // One letter each: plain cyan, bold cyan, bold cyan by number,
    // bold bright cyan, bold in a color above 15, bold RGB, bold in
    // the default foreground.
    let bytes: &[u8] = b"\x1b[36ma\x1b[0m\x1b[1;36mb\x1b[0m\x1b[1;38;5;6mc\x1b[0m\
\x1b[1;96md\x1b[0m\x1b[1;38;5;200me\x1b[0m\x1b[1;38;2;1;2;3mf\x1b[0m\x1b[1mg\x1b[0m";
    let colors = |theme: ResolvedTheme| {
        let mut state = TerminalState::new(80, 24, 1000, theme);
        state.process_bytes(bytes);
        let grid = state.grid_snapshot();
        (0..7).map(|col| grid.get(0, col).fg).collect::<Vec<_>>()
    };
    let (cyan, bright_cyan) = (theme.ansi(6), theme.ansi(14));
    assert_ne!(cyan, bright_cyan);

    let on = colors(theme.clone());
    assert_eq!(on[0], cyan, "plain text keeps its color");
    assert_eq!(on[1], bright_cyan, "bold cyan is bright cyan");
    assert_eq!(on[2], bright_cyan, "also when asked for by number");
    assert_eq!(on[3], bright_cyan, "bright stays bright");
    assert_eq!(
        on[6], theme.foreground,
        "the default color has no bright one"
    );

    let off = colors(ResolvedTheme {
        bold_is_bright: false,
        ..theme
    });
    assert_eq!(off[1], cyan, "off: bold text keeps the color it was given");
    assert_eq!(off[2], cyan);
    // What has no bright variant is the same either way.
    assert_eq!((on[4], on[5]), (off[4], off[5]));
    assert_eq!(off[5], Color::from_rgb(1, 2, 3));
}

/// `ls -G` on macOS sends bold and the color as two sequences, and
/// ends with a reset of the colors alone. The folder's name is
/// bright all the same.
#[test]
fn bold_and_color_sent_apart_are_bright_together() {
    let theme = ResolvedTheme::default();
    let mut state = TerminalState::new(80, 24, 1000, theme.clone());
    state.process_bytes(b"\x1b[1m\x1b[36mfolder\x1b[39;49m\x1b[0m plain");
    let grid = state.grid_snapshot();
    assert_eq!(grid.get(0, 0).fg, theme.ansi(14), "bright cyan");
    assert_eq!(grid.get(0, 5).fg, theme.ansi(14));
    assert_eq!(
        grid.get(0, 7).fg,
        theme.foreground,
        "and plain text after it"
    );
}

/// Reversed text (SGR 7) swaps the text's color and the background's:
/// with the default colors, with colors of its own, and on a blank —
/// the status line of `less` is mostly blanks. SGR 27 puts it back.
#[test]
fn reversed_text_swaps_its_colors() {
    let theme = ResolvedTheme::default();
    let mut state = TerminalState::new(80, 24, 1000, theme.clone());
    state.process_bytes(b"\x1b[7ma \x1b[27mb\x1b[31;44;7mc\x1b[0md");
    let grid = state.grid_snapshot();
    let colors = |col| (grid.get(0, col).fg, grid.get(0, col).bg);
    assert_eq!(colors(0), (theme.background, theme.foreground), "reversed");
    assert_eq!(colors(1), (theme.background, theme.foreground), "a blank");
    assert_eq!(colors(2), (theme.foreground, theme.background), "put back");
    assert_eq!(
        colors(3),
        (theme.ansi(4), theme.ansi(1)),
        "red on blue, reversed"
    );
    assert_eq!(colors(4), (theme.foreground, theme.background));
}

/// Links on the screen: a URL that wraps is one link over both rows;
/// one a program marked (OSC 8) keeps its own target, over a wrap
/// too, and a URL written on those cells does not make a second; one
/// with a wide character in it is whole; and one whose line runs off
/// the bottom of the screen is not offered at all.
#[test]
fn links_are_found_across_wraps_marks_and_wide_characters() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(b"go https://example.com/abcdef now\r\n");
    let grid = state.grid_snapshot();
    assert_eq!(grid.links.len(), 1);
    let link = &grid.links[0];
    assert_eq!(link.target, "https://example.com/abcdef");
    assert_eq!(link.cells.first(), Some(&(0, 3)));
    assert_eq!(
        link.cells.last(),
        Some(&(1, 8)),
        "it runs on to the next row"
    );
    assert_eq!(
        grid.link_at(1, 2).map(|l| l.target.as_str()),
        Some(link.target.as_str())
    );
    assert!(grid.link_at(1, 9).is_none());

    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(
        "\x1b]8;;https://real.example/\x1b\\see https://shown.example/long\x1b]8;;\x1b\\\r\n"
            .as_bytes(),
    );
    let grid = state.grid_snapshot();
    assert_eq!(grid.links.len(), 1, "{:?}", grid.links);
    assert_eq!(grid.links[0].target, "https://real.example/");
    assert_eq!(grid.links[0].cells.len(), 30, "all of it, over the wrap");

    let mut state = TerminalState::new(40, 4, 100, ResolvedTheme::default());
    state.process_bytes("https://例.com/x y\r\n".as_bytes());
    let grid = state.grid_snapshot();
    assert_eq!(grid.links[0].target, "https://例.com/x");

    // Four rows; the URL starts on the last and wraps on below it.
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(b"a\r\nb\r\nc\r\nhttps://example.com/secret-token-and-more");
    state.scroll_lines(1);
    let grid = state.grid_snapshot();
    assert!(
        grid.links.is_empty(),
        "half a URL is not a link: {:?}",
        grid.links
    );
    state.scroll_lines(-1);
    assert_eq!(state.grid_snapshot().links.len(), 1, "all of it on show");
}
