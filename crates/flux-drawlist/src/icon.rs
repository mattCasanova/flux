// A name. The renderer maps it to the SVG it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    ChevronDown,
    ChevronRight,
    EllipsisVertical,
    File,
    Folder,
    // The same, with its inside filled: a row of a list that is a folder.
    FolderFilled,
    GitBranch,
    Palette,
    PanelBottom,
    PanelLeft,
    Plus,
    Search,
    Settings,
    SquareTerminal,
    X,
}
