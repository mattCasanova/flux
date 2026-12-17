//! A terminal font that is not installed.

use super::cells::{cell, paper_grid, view};
use super::pixels::{menlo, renderer};
use flux_renderer::{Frame, GlyphStyle, Renderer, TerminalFont};
use flux_types::CellFlags;

/// A made-up family, 20 pixels high like the tests' Menlo.
const MISSING: TerminalFont<'static> = TerminalFont {
    family: "NoSuchFontXyz",
    ..menlo(20.0)
};

/// A row of text in a pane, as `renderer` draws it.
#[cfg(test)]
fn row_of_text(renderer: &mut Renderer) -> Frame {
    let mut grid = paper_grid();
    for (col, character) in "Mi0Ogl".chars().enumerate() {
        grid.set(1, col, cell(character, CellFlags::empty()));
    }
    renderer.set_pane_grid(1, &grid, view(false));
    renderer.capture().unwrap()
}

/// A terminal font that is not installed is replaced by a monospace
/// font Flux knows (Menlo, on a Mac), at launch and when the font is
/// built again: the cells are that font's size and the text is drawn
/// in it. (The text used to be drawn in whatever font the system
/// gave for an unknown name, with that font's metrics.)
#[test]
fn a_font_that_is_not_installed_is_replaced_by_a_known_monospace_one() {
    let Some(mut known) = renderer() else {
        return;
    };
    assert!(known.has_font_family("Menlo"), "these tests need Menlo");
    assert_eq!(known.terminal_family(), "Menlo");
    let mut missing =
        Renderer::new_headless(known_size().0, known_size().1, MISSING, GlyphStyle::Regular)
            .unwrap();
    assert!(!missing.has_font_family(MISSING.family));
    let theme = flux_types::ResolvedTheme::default();
    missing.set_clear_color(theme.background);
    missing.set_ui_theme(theme.ui);

    let same = |known: &mut Renderer, missing: &mut Renderer, when: &str| {
        assert_eq!(missing.terminal_family(), "Menlo", "{when}");
        let (a, b) = (known.cell_metrics(), missing.cell_metrics());
        assert_eq!(
            (a.width, a.height, a.baseline_offset),
            (b.width, b.height, b.baseline_offset),
            "{when}: the cells are Menlo's"
        );
        let (a, b) = (row_of_text(known), row_of_text(missing));
        assert!(a.rgba == b.rgba, "{when}: the text is drawn in Menlo");
    };
    same(&mut known, &mut missing, "at launch");
    known.rebuild_font(menlo(26.0)).unwrap();
    missing
        .rebuild_font(TerminalFont {
            size: 26.0,
            ..MISSING
        })
        .unwrap();
    same(&mut known, &mut missing, "built again");
}

/// A family that is not installed is not found, however often it is
/// looked for, and the renderer goes on drawing as it did. After the
/// system's fonts are read again (what finding a newly installed
/// font does) the text is the same pixels, the asked-for family is
/// remembered, and no icon is lost.
#[test]
fn looking_for_a_font_and_reading_the_fonts_again_change_nothing_drawn() {
    let Some(mut missing) =
        Renderer::new_headless(known_size().0, known_size().1, MISSING, GlyphStyle::Regular).ok()
    else {
        assert!(
            renderer().is_none(),
            "one renderer was built and not the other"
        );
        return;
    };
    assert_eq!(missing.terminal_family_asked(), MISSING.family);
    let before = row_of_text(&mut missing);
    assert!(!missing.find_font_family(MISSING.family));
    assert!(missing.find_font_family("menlo"), "installed: found");
    assert!(
        row_of_text(&mut missing).rgba == before.rgba,
        "nothing changed"
    );
    missing.read_fonts_again().unwrap();
    assert_eq!(missing.terminal_family_asked(), MISSING.family);
    assert_eq!(missing.terminal_family(), "Menlo");
    assert!(
        row_of_text(&mut missing).rgba == before.rgba,
        "the same text"
    );
    assert_eq!(missing.missing_icons(), Vec::new(), "the icons are there");
}

/// The size of the tests' window.
const fn known_size() -> (u32, u32) {
    (super::pixels::WIDTH, super::pixels::HEIGHT)
}
