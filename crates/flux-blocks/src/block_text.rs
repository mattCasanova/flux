use std::fmt;
use std::ops::Range;

use crate::block::{BlockId, Ran};
use crate::column::Column;
use crate::command::CommandLine;
use crate::place::Place;

// Which of a block's text: the line its shell said was run, what that
// wrote, or the line, a line's end and what it wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockPart {
    Command,
    Output,
    Both,
}

// What a block has to copy, as it is now: a line its shell said, and
// output with something in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockOffers {
    pub command: bool,
    pub output: bool,
}

// Text read from a block. It is empty where that part has nothing in it.
#[derive(Clone, PartialEq, Eq)]
pub struct BlockText {
    pub text: String,
    // Its first lines have gone, past the budget or wiped: this is what
    // is left of it.
    pub lost_its_start: bool,
}

// It is what a person typed and a program printed.
impl fmt::Debug for BlockText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlockText")
            .field("lost_its_start", &self.lost_its_start)
            .finish_non_exhaustive()
    }
}

// A block is named by its prompt's, which is the same from the prompt's
// start until its command has ended, and after. The old Flux's reader
// (`state/block_text.rs`), on lines and not on a grid's rows. A column
// gives these as its own (`Column::block_offers`, `Column::block_text`).

pub(crate) fn offers(column: &Column<'_>, prompt: BlockId) -> Option<BlockOffers> {
    let ran = column.chunks().kept().at_prompt(prompt)?.ran;
    Some(BlockOffers {
        command: ran.and_then(said).is_some(),
        output: ran.is_some_and(|ran| is_written_in(column, &output_of(column, ran).0)),
    })
}

// Blanks at a line's end and blank lines at the output's end are no part
// of it: a screen does not tell a blank typed from a cell nothing was
// written on.
pub(crate) fn text(column: &Column<'_>, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
    let ran = column.chunks().kept().at_prompt(prompt)?.ran;
    let command = ran.and_then(said);
    let output = ran.map(|ran| {
        let (lines, lost_its_start) = output_of(column, ran);
        BlockText {
            text: column.text(&lines).trim_end().to_owned(),
            lost_its_start,
        }
    });
    let whole = |text: String| BlockText {
        text,
        lost_its_start: false,
    };
    let nothing = || whole(String::new());
    Some(match part {
        BlockPart::Command => whole(command.unwrap_or_default()),
        BlockPart::Output => output.unwrap_or_else(nothing),
        BlockPart::Both => match (command, output) {
            (Some(command), Some(output)) if !output.text.is_empty() => BlockText {
                text: format!("{command}\n{}", output.text),
                ..output
            },
            (Some(command), _) => whole(command),
            (None, output) => output.unwrap_or_else(nothing),
        },
    })
}

// The lines a command wrote that are there still, to the column's end
// while no block has begun after it; and whether its first have gone.
fn output_of(column: &Column<'_>, ran: Ran<'_>) -> (Range<Place>, bool) {
    let chunks = column.chunks();
    let gone = chunks.kept().gone;
    let end = ran.end.map_or_else(
        || chunks.place(chunks.end(), 0),
        |after| Place::new(after.max(gone), 0),
    );
    let start = Place::new(ran.first.max(gone), 0).min(end);
    (start..end, ran.first < gone)
}

// Whether anything but blanks is. No more is read than up to the first
// thing there.
fn is_written_in(column: &Column<'_>, lines: &Range<Place>) -> bool {
    (lines.start.line..=lines.end.line).any(|line| {
        let to = if line == lines.end.line {
            lines.end.cells
        } else {
            usize::MAX
        };
        let characters = column.characters_of(line);
        let mut before_its_end = characters.iter().filter(|(on, _)| on.start < to);
        before_its_end.any(|(_, character)| !character.is_whitespace())
    })
}

// The line as its shell said it. One too long to be said, or not said at
// all, is not read back from the screen: a prompt's own text stands
// before it there.
fn said(ran: Ran<'_>) -> Option<String> {
    match ran.command.line() {
        CommandLine::Said(line) => Some(String::from_utf8_lossy(line.as_bytes()).into_owned()),
        CommandLine::TooLong | CommandLine::NotKnown => None,
    }
}
