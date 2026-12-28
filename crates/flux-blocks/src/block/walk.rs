use super::{BlockId, Blocks, Kept, is_shown};
use crate::command::Run;

// A prompt a pane heads with a strip, as one to step to: the line its strip
// stands above, and whether a command begun at it has ended.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Walked {
    pub(crate) id: BlockId,
    pub(crate) first: usize,
    pub(crate) has_ended: bool,
}

// Oldest first. Every block is looked at: this is asked at a key, and
// never to draw.
pub(crate) fn walked(
    blocks: &Blocks,
    gone: usize,
    floor: usize,
) -> impl DoubleEndedIterator<Item = Walked> + '_ {
    let prompts = blocks.kept.iter().enumerate();
    prompts
        .filter(move |(_, block)| block.is_prompt() && is_shown(block.first, gone, floor))
        .map(move |(index, block)| {
            let ran = blocks.kept.get(index + 1).and_then(Kept::command);
            Walked {
                id: block.id,
                first: block.first.max(gone),
                has_ended: ran.is_some_and(|command| command.run() != Run::Running),
            }
        })
}
