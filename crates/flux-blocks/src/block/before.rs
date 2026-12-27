use super::{Blocks, Prompted, is_shown};

// The prompt of the block the last line before `line` is in. None where
// that line is in no prompt's block, or in one the pane shows no strip
// for.
pub(crate) fn prompt_before(
    blocks: &Blocks,
    line: usize,
    gone: usize,
    floor: usize,
) -> Option<Prompted<'_>> {
    let after = blocks
        .kept
        .partition_point(|block| block.first.max(gone) < line);
    let last = after.checked_sub(1)?;
    let in_it = blocks.kept.get(last)?;
    let at = if in_it.is_prompt() {
        last
    } else {
        // A command's prompt is the block before it. Lines written after
        // a command ended, at no prompt, are in neither.
        in_it.command()?;
        last.checked_sub(1)?
    };
    let block = blocks.kept.get(at)?;
    let prompt = Prompted {
        id: block.id,
        place: block.place()?,
        first: block.first,
        next: blocks.kept.get(at + 1),
    };
    is_shown(block.first, gone, floor).then_some(prompt)
}
