//! Flux's icon font: a small font compiled into the binary (a subset
//! of Lucide; see `resources/icon-font/README.md`). The names of the
//! icons live in `flux-types`. This is which code point each name is
//! in this font. Glyphs are shaped and cached like any other UI glyph.

use flux_types::Icon;

/// The icon font, and the family name it carries.
pub(crate) const ICON_FONT: &[u8] =
    include_bytes!("../../../../resources/icon-font/lucide-subset.ttf");
pub(crate) const ICON_FAMILY: &str = "Flux Icons";

/// The icon's code point in the icon font.
#[must_use]
pub(crate) const fn glyph(icon: Icon) -> char {
    match icon {
        Icon::Search => '\u{e151}',
        Icon::Settings => '\u{e154}',
        Icon::SquareTerminal => '\u{e20a}',
        Icon::Terminal => '\u{e181}',
        Icon::PanelLeft => '\u{e12a}',
        Icon::Folder => '\u{e0d7}',
        Icon::GitBranch => '\u{e0e2}',
        Icon::X => '\u{e1b2}',
        Icon::ChevronRight => '\u{e06f}',
        Icon::ChevronDown => '\u{e06d}',
        Icon::Command => '\u{e09a}',
        Icon::Palette => '\u{e1dd}',
        Icon::Keyboard => '\u{e284}',
        Icon::Plus => '\u{e13d}',
        Icon::Check => '\u{e06c}',
        Icon::Bell => '\u{e059}',
        Icon::File => '\u{e0c0}',
        Icon::SlidersHorizontal => '\u{e29a}',
        Icon::Columns2 => '\u{e098}',
        Icon::Rows2 => '\u{e439}',
        Icon::Maximize2 => '\u{e113}',
        Icon::Info => '\u{e0f9}',
        Icon::TriangleAlert => '\u{e193}',
        Icon::Sun => '\u{e178}',
        Icon::Moon => '\u{e11e}',
        Icon::Copy => '\u{e09e}',
        Icon::Pencil => '\u{e1f9}',
        Icon::Trash2 => '\u{e18e}',
        Icon::RotateCcw => '\u{e148}',
        Icon::Save => '\u{e14d}',
    }
}
