use flux_math::Rect;

use crate::draw_list::Item;

// A stretch of the window that changes on its own, named so that whoever
// draws a list can keep what it made of a part from one frame to the next
// and make again only the parts that are not as they were. The number is
// the pane's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    TitleBar,
    Output(u64),
    InputBox(u64),
    Foot,
    Sidebar,
    Menu,
    Over,
    Notice,
    Tooltip,
}

// The items of one part, or of what lies between two with no name, in
// the list's order, each with the rect it shows inside.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub part: Option<Part>,
    pub items: Vec<Item>,
    pub clips: Vec<Option<Rect>>,
}
