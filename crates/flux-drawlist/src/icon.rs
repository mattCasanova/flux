// A name. The renderer maps it to the SVG it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    ChevronDown,
    File,
    Folder,
    GitBranch,
    Palette,
    PanelLeft,
    Plus,
    Search,
    Settings,
    SquareTerminal,
}
