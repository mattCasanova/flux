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
    pub const ALL: [Self; 30] = [
        Self::Search,
        Self::Settings,
        Self::SquareTerminal,
        Self::Terminal,
        Self::PanelLeft,
        Self::Folder,
        Self::GitBranch,
        Self::X,
        Self::ChevronRight,
        Self::ChevronDown,
        Self::Command,
        Self::Palette,
        Self::Keyboard,
        Self::Plus,
        Self::Check,
        Self::Bell,
        Self::File,
        Self::SlidersHorizontal,
        Self::Columns2,
        Self::Rows2,
        Self::Maximize2,
        Self::Info,
        Self::TriangleAlert,
        Self::Sun,
        Self::Moon,
        Self::Copy,
        Self::Pencil,
        Self::Trash2,
        Self::RotateCcw,
        Self::Save,
    ];

    /// The icon's code point in the icon font.
    pub(crate) const fn glyph(self) -> char {
        match self {
            Self::Search => '\u{e151}',
            Self::Settings => '\u{e154}',
            Self::SquareTerminal => '\u{e20a}',
            Self::Terminal => '\u{e181}',
            Self::PanelLeft => '\u{e12a}',
            Self::Folder => '\u{e0d7}',
            Self::GitBranch => '\u{e0e2}',
            Self::X => '\u{e1b2}',
            Self::ChevronRight => '\u{e06f}',
            Self::ChevronDown => '\u{e06d}',
            Self::Command => '\u{e09a}',
            Self::Palette => '\u{e1dd}',
            Self::Keyboard => '\u{e284}',
            Self::Plus => '\u{e13d}',
            Self::Check => '\u{e06c}',
            Self::Bell => '\u{e059}',
            Self::File => '\u{e0c0}',
            Self::SlidersHorizontal => '\u{e29a}',
            Self::Columns2 => '\u{e098}',
            Self::Rows2 => '\u{e439}',
            Self::Maximize2 => '\u{e113}',
            Self::Info => '\u{e0f9}',
            Self::TriangleAlert => '\u{e193}',
            Self::Sun => '\u{e178}',
            Self::Moon => '\u{e11e}',
            Self::Copy => '\u{e09e}',
            Self::Pencil => '\u{e1f9}',
            Self::Trash2 => '\u{e18e}',
            Self::RotateCcw => '\u{e148}',
            Self::Save => '\u{e14d}',
        }
    }
}
