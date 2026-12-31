use super::{State, as_left, colors, foot, live, over, refusal};
use crate::contents::{beside, changes, completions, menus};
use crate::handed::Handed;
use crate::history::seconds;
use crate::news::News;
use crate::typing::ReadBy;

// What another thread told the engine. Each kind goes on to the part
// it is about. What failed out there is said on screen as an action
// refused is, and not in the log again: whoever saw it fail said it
// there, at the level it judged.
pub(super) fn hear(state: &mut State, news: News, handed: Handed<'_>) -> bool {
    let now = handed.now;
    match news {
        // The engine's own, which does not hand it on.
        News::Saved(_) => false,
        News::NotSaved(not_saved) => {
            if as_left::keeps_quiet(state, &not_saved) {
                return false;
            }
            colors::not_saved(state, &not_saved, now);
            true
        }
        // The take may learn that the shell has ended. Nothing is
        // closed here: the keep that follows every change asks each
        // pane, and closes that one.
        News::Shell(pane) => state.contents.take(pane),
        News::Branch(read) => state.contents.branch_is(read),
        News::Changes(read) => changes::hear(&mut state.contents, read),
        News::History(found) => {
            state.history.hear(found);
            false
        }
        News::Completion(found) => {
            let by = ReadBy {
                home: state.home.as_deref(),
                rules: state.contents.rules(),
            };
            let offered = completions::hear(&mut state.contents, &found, by);
            foot::answered(state, offered, now)
        }
        // The colors are looked at after every change.
        News::Paths(found) => {
            beside::hear(&mut state.contents, found);
            false
        }
        News::Detail(found) => menus::detail_is(&mut state.contents, &found, seconds(handed.date)),
        News::Settings(read) => live::take(state, read, now),
        // The page is told at the keep that follows.
        News::Themes(listed) => {
            state.themes = listed;
            over::themes_listed(state)
        }
        News::Fonts(installed) => {
            state.fonts = installed;
            false
        }
        News::Colored(colored) => colors::hear(state, colored, now),
        News::Tabs(news) => refusal::tabs(state, news, now),
    }
}
