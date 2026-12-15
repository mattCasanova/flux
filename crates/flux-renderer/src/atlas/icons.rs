//! Flux's icons: glyphs of a small icon font compiled into the
//! binary (a subset of Lucide; see `resources/icon-font/README.md`).
//! They are shaped and cached like any other UI glyph.

/// The icon font, and the family name it carries.
pub(crate) const ICON_FONT: &[u8] =
    include_bytes!("../../../../resources/icon-font/lucide-subset.ttf");
pub(crate) const ICON_FAMILY: &str = "Flux Icons";

/// An icon Flux can draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Lucide `search`.
    Search,
    /// Lucide `settings`.
    Settings,
    /// Lucide `square-terminal`.
    SquareTerminal,
    /// Lucide `terminal`.
    Terminal,
    /// Lucide `panel-left`.
    PanelLeft,
    /// Lucide `folder`.
    Folder,
    /// Lucide `git-branch`.
    GitBranch,
    /// Lucide `x`.
    X,
    /// Lucide `chevron-right`.
    ChevronRight,
    /// Lucide `chevron-down`.
    ChevronDown,
    /// Lucide `command`.
    Command,
    /// Lucide `palette`.
    Palette,
    /// Lucide `keyboard`.
    Keyboard,
    /// Lucide `plus`.
    Plus,
    /// Lucide `check`.
    Check,
    /// Lucide `bell`.
    Bell,
    /// Lucide `file`.
    File,
    /// Lucide `sliders-horizontal`.
    SlidersHorizontal,
    /// Lucide `columns-2`.
    Columns2,
    /// Lucide `rows-2`.
    Rows2,
    /// Lucide `maximize-2`.
    Maximize2,
    /// Lucide `info`.
    Info,
    /// Lucide `triangle-alert`.
    TriangleAlert,
    /// Lucide `sun`.
    Sun,
    /// Lucide `moon`.
    Moon,
    /// Lucide `copy`.
    Copy,
    /// Lucide `pencil`.
    Pencil,
    /// Lucide `trash-2`.
    Trash2,
    /// Lucide `rotate-ccw`.
    RotateCcw,
    /// Lucide `save`.
    Save,
}

impl Icon {
    /// Every icon, for tests and galleries.
    pub const ALL: [Icon; 30] = [
        Icon::Search,
        Icon::Settings,
        Icon::SquareTerminal,
        Icon::Terminal,
        Icon::PanelLeft,
        Icon::Folder,
        Icon::GitBranch,
        Icon::X,
        Icon::ChevronRight,
        Icon::ChevronDown,
        Icon::Command,
        Icon::Palette,
        Icon::Keyboard,
        Icon::Plus,
        Icon::Check,
        Icon::Bell,
        Icon::File,
        Icon::SlidersHorizontal,
        Icon::Columns2,
        Icon::Rows2,
        Icon::Maximize2,
        Icon::Info,
        Icon::TriangleAlert,
        Icon::Sun,
        Icon::Moon,
        Icon::Copy,
        Icon::Pencil,
        Icon::Trash2,
        Icon::RotateCcw,
        Icon::Save,
    ];

    /// The icon's code point in the icon font.
    pub(crate) fn glyph(self) -> char {
        match self {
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
}
