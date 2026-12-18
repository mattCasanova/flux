//! The kit: what Flux's own screens are built from.
//!
//! A screen draws on a [`Canvas`]. The canvas knows the screen's
//! scale, the theme's colors and the glyph cache, and offers the
//! parts: shapes and text at the bottom, then panels, rows and
//! controls made of them. Sizes are in points and come from
//! [`measure`]; nothing in a screen is a raw rectangle or a number
//! of its own.

mod canvas;
pub(crate) mod controls;
pub(crate) mod keycap;
pub(crate) mod measure;
mod row;
mod screen;
mod shape;

pub(crate) use canvas::{Canvas, Label, inked};
pub(crate) use row::{
    Band, ListRow, Span, centered, cut_start_to_cells, cut_to_cells, least_of_path, list_row_height,
};
pub(crate) use screen::{Screen, Sends};
pub(crate) use shape::{Outline, Shadow, between, has_room};

#[cfg(test)]
mod tests {
    /// The screens built on the kit, by source. A new screen goes on
    /// this list. (Not on it: the input bar and the find bar, which
    /// sit on the terminal's own grid and are drawn cell by cell; and
    /// `changes/hits.rs` and `footer/state.rs`, which keep cells and
    /// draw none.)
    const SCREENS: [(&str, &str); 23] = [
        ("card/mod.rs", include_str!("../card/mod.rs")),
        ("changes.rs", include_str!("../changes.rs")),
        ("changes/header.rs", include_str!("../changes/header.rs")),
        ("changes/layout.rs", include_str!("../changes/layout.rs")),
        ("changes/paint.rs", include_str!("../changes/paint.rs")),
        ("changes/rows.rs", include_str!("../changes/rows.rs")),
        ("dialog.rs", include_str!("../dialog.rs")),
        ("footer.rs", include_str!("../footer.rs")),
        ("footer/layout.rs", include_str!("../footer/layout.rs")),
        ("history/mod.rs", include_str!("../history/mod.rs")),
        ("overlay.rs", include_str!("../overlay.rs")),
        ("overlay/layout.rs", include_str!("../overlay/layout.rs")),
        ("overlay/paint.rs", include_str!("../overlay/paint.rs")),
        ("sidebar.rs", include_str!("../sidebar.rs")),
        ("sidebar/panel.rs", include_str!("../sidebar/panel.rs")),
        (
            "sidebar/panel/name_field.rs",
            include_str!("../sidebar/panel/name_field.rs"),
        ),
        ("sidebar/sweep.rs", include_str!("../sidebar/sweep.rs")),
        ("notice.rs", include_str!("../notice.rs")),
        ("titlebar.rs", include_str!("../titlebar.rs")),
        ("page.rs", include_str!("../page.rs")),
        ("popup.rs", include_str!("../popup.rs")),
        ("popup/menu.rs", include_str!("../popup/menu.rs")),
        ("popup/detail.rs", include_str!("../popup/detail.rs")),
    ];

    /// The code of a file without its tests and comments.
    fn code(source: &str) -> String {
        source
            .split("#[cfg(test)]")
            .next()
            .unwrap_or("")
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Whether `line` turns a bare number of points into pixels.
    fn has_bare_size(line: &str) -> bool {
        [".pt(", ".px("].iter().any(|call| {
            line.split(call)
                .skip(1)
                .any(|rest| rest.chars().next().is_some_and(|c| c.is_ascii_digit()))
        })
    }

    /// The kit is a layer, and this keeps the easy slips out: a screen
    /// draws through the canvas and takes its sizes from `measure`.
    /// It does not build a raw instance (by a literal, a constructor
    /// or the terminal's glyph call), turn a bare number into pixels,
    /// or keep a size of its own. (A check of the text, not a proof: a
    /// size smuggled through a `let` gets past it. Review catches
    /// those.)
    #[test]
    fn screens_draw_through_the_kit_only() {
        for (name, source) in SCREENS {
            let code = code(source);
            for raw in ["CellInstance", "render_glyph("] {
                assert!(
                    !code.contains(raw),
                    "{name} has `{raw}`: it builds a raw instance; draw it with the canvas"
                );
            }
            for (number, line) in code.lines().enumerate() {
                assert!(
                    !has_bare_size(line),
                    "{name}:{}: a bare number of points; name it in kit/measure.rs: {line}",
                    number + 1
                );
                // (A `const fn` that takes an `f32` is not a size.)
                let own_size = line.contains("const ")
                    && !line.contains("const fn ")
                    && line.contains(": f32");
                assert!(
                    !own_size,
                    "{name}:{}: a size of its own; it belongs in kit/measure.rs: {line}",
                    number + 1
                );
            }
        }
    }

    /// The check itself: each slip it is there for is caught.
    #[test]
    fn the_check_for_bare_sizes_sees_them() {
        for (line, want) in [
            ("let pad = canvas.pt(4.0);", true),
            ("let pad = canvas.px(12.0).max(1.0);", true),
            ("let pad = canvas.px(measure::CARD_PAD);", false),
            ("let pad = self.pt(measure::LABEL_PT) * 1.25;", false),
        ] {
            assert_eq!(has_bare_size(line), want, "{line}");
        }
    }

    /// The kit's own parts take their sizes from `measure` too.
    #[test]
    fn the_kit_has_no_bare_sizes_either() {
        for (name, source) in [
            ("canvas.rs", include_str!("canvas.rs")),
            ("controls.rs", include_str!("controls.rs")),
            ("keycap.rs", include_str!("keycap.rs")),
            ("row.rs", include_str!("row.rs")),
        ] {
            for (number, line) in code(source).lines().enumerate() {
                assert!(!has_bare_size(line), "{name}:{}: {line}", number + 1);
            }
        }
    }
}
