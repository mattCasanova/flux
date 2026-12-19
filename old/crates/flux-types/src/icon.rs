//! An icon Flux can draw. The names live here. The icon font, and
//! which code point each name is in that font, live in the renderer.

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
}
