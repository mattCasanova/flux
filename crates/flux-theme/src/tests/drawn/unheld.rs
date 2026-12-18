//! The pairs no check holds, measured as drawn by the same sums as
//! the checks, so one theme can be read against the rest. There is no
//! floor: these numbers are for reading. Run with `--nocapture` to see
//! the table.

use super::*;

/// One theme's pairs that no check holds, each a contrast.
struct Unheld {
    /// Foreground text on the focused search match.
    focused_match: f32,
    /// Foreground text on any other search match.
    any_match: f32,
    /// The least of the sixteen on the selection, but for the ground,
    /// with its name.
    least_on_selection: (&'static str, f32),
    /// The cursor block inside a selection.
    cursor_on_selection: f32,
    /// Dim bright black on the background: zsh's hints, dimmed.
    dim_bright_black: f32,
}

/// `theme`'s pairs that no check holds, measured as drawn.
fn unheld(theme: &ResolvedTheme) -> Unheld {
    let on_tint = |tint| contrast(theme.foreground, tinted(theme.background, tint));
    let selection = drawn_selection(theme);
    let least_on_selection = off_ground(theme)
        .map(|(index, key)| (key, contrast(theme.ansi(index), selection)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .expect("at most two of the sixteen are ground");
    let bright_black = drawn_dim(theme, theme.ansi(8));
    Unheld {
        focused_match: on_tint(theme.ui.search_focus),
        any_match: on_tint(theme.ui.search_match),
        least_on_selection,
        cursor_on_selection: contrast(drawn_cursor(theme), selection),
        dim_bright_black: contrast(bright_black, theme.background),
    }
}

/// The table's head, its columns as wide as `row`'s.
const HEAD: &str = "theme                  focused  match  least on selection    cursor on selection  dim bright black";

/// One theme's line of the table.
fn row(name: &str, unheld: &Unheld) -> String {
    let (key, least) = unheld.least_on_selection;
    format!(
        "{name:<22} {:>8.2} {:>6.2}  {key:<14} {least:>5.2}  {:>19.2}  {:>16.2}",
        unheld.focused_match, unheld.any_match, unheld.cursor_on_selection, unheld.dim_bright_black,
    )
}

#[test]
fn the_pairs_not_held_are_measured_for_every_built_in_theme() {
    let rows: Vec<String> = BUILT_IN
        .iter()
        .map(|(name, _)| row(name, &unheld(&Themes::built_in().load(name).unwrap().theme)))
        .collect();
    println!("{HEAD}");
    for line in &rows {
        println!("{line}");
    }
    assert_eq!(rows.len(), BUILT_IN.len());
    for (line, (name, _)) in rows.iter().zip(BUILT_IN) {
        assert!(line.starts_with(name), "{line}");
    }
}

/// Each pair is measured on what is drawn: the two match tints and
/// the selection laid over the background, the cursor block on the
/// selection, bright black dimmed; the least of the sixteen skips the
/// ground (black, here the background).
#[test]
fn each_pair_not_held_is_measured_as_drawn() {
    let text = format!("{PLAIN}search_match = \"#d0b0504d\"\nsearch_focus = \"#ff8000\"\n");
    let theme = parse(&text, "made").unwrap().theme;
    assert_eq!(
        row("made", &unheld(&theme)),
        "made                       1.63   5.94  bright_black    2.19                 7.03              2.25"
    );
}
