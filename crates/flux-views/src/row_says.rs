use std::time::Instant;

use flux_paneframe::{HiddenBytes, Progress, Stands};

// What a tab's row says of what its shells do, besides the tab's name:
// plain values, worked out by whoever keeps the shells each time a row is
// drawn. All of it is none for a tab whose shells send no marks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowSays {
    // Of its pane in focus: the command that runs there, whole and as it
    // was typed, the title that has set, and the branch of the folder it
    // is in.
    pub title: Option<HiddenBytes>,
    pub command: Option<HiddenBytes>,
    pub branch: Option<HiddenBytes>,
    // And the line its program gives of what it is doing: a program's
    // words, which a card says in quotes.
    pub doing: Option<HiddenBytes>,
    // Of all its panes.
    pub dot: Option<Dot>,
    pub bar: Option<Bar>,
}

// The bar along the foot of a tab's row: how far a program there says its
// work has got. A tab shows the strongest of its panes', by the order
// `Progress` has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bar {
    pub progress: Progress,
    // When its command was first seen to run, once that is stamped: what
    // a bar that slides counts its place from, so it starts at the row's
    // left and has no moment of its own to keep.
    pub since: Option<Instant>,
}

impl Bar {
    // At work, and no saying how far: a piece that slides across, where
    // the settings let the sidebar move. Frames are owed while one does.
    #[must_use]
    pub const fn slides(self) -> bool {
        matches!(self.progress.stands, Stands::Going) && self.progress.done.is_none()
    }
}

// The mark on a tab's icon. A tab shows the strongest of what its panes
// say, and this order, the weakest first, is the only place that says
// which that is. It is the old Flux's: a program that has stopped to ask
// comes before everything, as it will not move until it is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dot {
    // A command ended while its tab was not in front.
    Finished,
    // A command runs, reads keys and has gone quiet: it waits for the
    // person. Drawn hollow.
    Waiting,
    Running,
    // A program rang the bell while nobody was looking. It is over
    // `Running`, as one that rings is nearly always still running.
    Bell,
    // One ended so, with a code that is not 0.
    Failed,
    // A program says it has stopped for the person: to be let do
    // something, to be answered, to be signed in.
    NeedsYou,
}
