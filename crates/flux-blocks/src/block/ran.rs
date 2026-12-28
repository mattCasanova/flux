use super::{BlockId, Blocks};
use crate::command::Command;

// What was started at a prompt that is there still. None where nothing
// was: Ctrl+C or an empty line left it, or it waits.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AtPrompt<'a> {
    pub(crate) ran: Option<Ran<'a>>,
}

// A command and the lines it wrote, by their numbers: from its first to
// the first of the block after it, where one has begun.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ran<'a> {
    pub(crate) command: &'a Command,
    pub(crate) first: usize,
    pub(crate) end: Option<usize>,
}

// None where the prompt has gone.
pub(crate) fn at_prompt(blocks: &Blocks, prompt: BlockId) -> Option<AtPrompt<'_>> {
    let is_it = |block: &super::Kept| block.id == prompt && block.is_prompt();
    let at = blocks.kept.iter().rposition(is_it)?;
    let ran = blocks.kept.get(at + 1).and_then(|next| {
        Some(Ran {
            command: next.command()?,
            first: next.first,
            end: blocks.kept.get(at + 2).map(|after| after.first),
        })
    });
    Some(AtPrompt { ran })
}
