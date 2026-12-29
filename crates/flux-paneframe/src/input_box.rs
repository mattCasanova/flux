use flux_blocks::Headed;
use flux_math::RowsTall;

// The room at a pane's foot for the box a line is typed in, under all the
// frame's rows.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxRoom {
    pub stands: BoxStands,
    // All of it, with what it is headed by.
    pub tall: RowsTall,
    // The newest prompt, and no command. None until the shell has drawn
    // one. While the box is open the prompt's own rows are not among the
    // frame's unless something is written there, and no strip is.
    pub heads: Option<Headed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxStands {
    // The shell's prompt waits for the line.
    Open,
    // It does not, or not yet: a command runs, or the last has just ended.
    Dim,
}
