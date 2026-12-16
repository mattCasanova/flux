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
mod shape;

pub(crate) use canvas::{Canvas, Label};
pub(crate) use row::{Band, ListRow, centered, cut_to_cells, list_row_height};
pub(crate) use shape::{between, contains};

#[cfg(test)]
mod tests {
    /// The screens built on the kit, by source. A new screen goes on
    /// this list.
    const SCREENS: [(&str, &str); 7] = [
        ("card.rs", include_str!("../card.rs")),
        ("history.rs", include_str!("../history.rs")),
        ("overlay.rs", include_str!("../overlay.rs")),
        ("sidebar.rs", include_str!("../sidebar.rs")),
        ("notice.rs", include_str!("../notice.rs")),
        ("titlebar.rs", include_str!("../titlebar.rs")),
        ("page.rs", include_str!("../page.rs")),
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

    /// The kit is a layer, and this keeps the easy slips out: a screen
    /// draws through the canvas and takes its sizes from `measure`.
    /// It does not build a raw instance, turn a bare number into
    /// pixels, or keep a size of its own. (A check of the text, not a
    /// proof: a size smuggled through a `let` gets past it. Review
    /// catches those.)
    #[test]
    fn screens_draw_through_the_kit_only() {
        for (name, source) in SCREENS {
            let code = code(source);
            assert!(
                !code.contains("CellInstance {"),
                "{name} builds a raw instance: draw it with the canvas"
            );
            for (number, line) in code.lines().enumerate() {
                let bare_size = line
                    .split(".pt(")
                    .skip(1)
                    .any(|rest| rest.chars().next().is_some_and(|c| c.is_ascii_digit()));
                assert!(
                    !bare_size,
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
                let bare = line
                    .split(".pt(")
                    .skip(1)
                    .any(|rest| rest.chars().next().is_some_and(|c| c.is_ascii_digit()));
                assert!(!bare, "{name}:{}: {line}", number + 1);
            }
        }
    }
}
