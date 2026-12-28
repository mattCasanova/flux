use flux_paneframe::NoClear;
use flux_screenbuffer::Screen;

use crate::cuts::Prompt;

// Why a pane is not to be cleared now, the old Flux's rules: there is a
// prompt to keep whole only where its shell waits at one. A line taken
// at it is a command about to run.
pub(crate) const fn why_not(in_front: Screen, prompt: Prompt, runs: bool) -> Option<NoClear> {
    match (in_front, prompt) {
        (Screen::Alternate, _) => Some(NoClear::FullScreen),
        (Screen::Main, Prompt::Open) => None,
        (Screen::Main, Prompt::LineTaken) => Some(NoClear::CommandRuns),
        (Screen::Main, Prompt::Closed) if runs => Some(NoClear::CommandRuns),
        (Screen::Main, Prompt::Closed | Prompt::Drawing) => Some(NoClear::NoPrompt),
    }
}
