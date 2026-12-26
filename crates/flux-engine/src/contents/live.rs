use flux_views::TerminalStyle;

use super::Contents;
use crate::live::PaneRules;

// The settings file changed while Flux runs. The next keep tells each
// shell the size its pane has in the new cell. The lines kept are those of
// a shell started from now on: one that runs keeps its own.
pub(crate) const fn take(
    contents: &mut Contents,
    terminal: TerminalStyle,
    lines: usize,
    rules: PaneRules,
) {
    contents.terminal = terminal;
    contents.scrollback_lines = lines;
    contents.rules = rules;
}
