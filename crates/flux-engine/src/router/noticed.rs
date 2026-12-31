use std::time::Instant;

use flux_notices::Notice;
use flux_paneframe::ProgramNotice;

use super::State;

// A notice a program put up in a tab that is behind (`OSC 9`,
// `OSC 777;notify`) is said on Flux's one line, as its tab is marked
// (`watched.rs`). It is led by the tab's name and stands in quotes: these
// are a program's words, and must not pass for Flux's. Of several at once
// the last stands, as with any notice. True when one was said.
pub(super) fn say(state: &mut State, now: Instant) -> bool {
    let mut said = false;
    for tab in state.mux.tabs() {
        for pane in tab.pane_ids() {
            let Some(notice) = state.contents.notice_to_say(pane) else {
                continue;
            };
            let name = tab.title(state.home.as_deref());
            let words = Notice::info(worded(&name, &notice));
            state.notices.say(words, now);
            said = true;
        }
    }
    said
}

fn worded(tab: &str, notice: &ProgramNotice) -> String {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let body = text(notice.body.as_bytes());
    match &notice.title {
        Some(title) => {
            let title = text(title.as_bytes());
            format!("{tab}: \u{201c}{title}: {body}\u{201d}")
        }
        None => format!("{tab}: \u{201c}{body}\u{201d}"),
    }
}
