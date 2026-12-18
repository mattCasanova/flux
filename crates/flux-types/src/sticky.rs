//! The header that sticks to a pane's top edge while its block's own
//! is scrolled off above.

use crate::Heading;

/// The floating block header (#28): shown along the pane's top edge
/// while the block's own header rows are scrolled off above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickyHeader {
    /// The block's command line, as the header shows it. Never empty.
    pub command: String,
    /// The command exited nonzero.
    pub failed: bool,
    /// Block still executing (no exit yet).
    pub running: bool,
    /// The pointer is over the block: its dots (`⋮`) are drawn in the
    /// bar's last cell.
    pub dots: bool,
    /// The block's heading, when Flux heads it: the header then sticks
    /// as the block shows it, two rows, the heading over the command.
    pub heading: Option<Heading>,
    /// How many of its rows the next block's header has pushed up out
    /// of the pane: it comes up under this one and takes its place a
    /// row at a time.
    pub lift: usize,
}

impl StickyHeader {
    /// How many rows at the top of the pane it covers: the command's
    /// row, under the heading's when Flux heads the block, less those
    /// pushed out.
    #[must_use]
    pub fn rows(&self) -> usize {
        (1 + usize::from(self.heading.is_some())).saturating_sub(self.lift)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A header that sticks, headed or not, pushed up `lift` rows.
    fn stuck(headed: bool, lift: usize) -> StickyHeader {
        StickyHeader {
            command: "ls".to_string(),
            failed: false,
            running: false,
            dots: false,
            heading: headed.then(Heading::default),
            lift,
        }
    }

    /// The command's row alone, or the heading's over it; each row
    /// pushed out is one fewer, and none is the least.
    #[test]
    fn rows_are_the_command_and_its_heading_less_those_pushed_out() {
        let cases = [
            ((false, 0), 1),
            ((false, 1), 0),
            ((true, 0), 2),
            ((true, 1), 1),
            ((true, 2), 0),
            ((true, 3), 0),
        ];
        for ((headed, lift), rows) in cases {
            assert_eq!(stuck(headed, lift).rows(), rows, "{headed} {lift}");
        }
    }
}
