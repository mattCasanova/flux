// A name. The renderer maps it to the SVG it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    File,
    Folder,
    GitBranch,
    PanelLeft,
    Plus,
    Search,
    Settings,
    SquareTerminal,
}
