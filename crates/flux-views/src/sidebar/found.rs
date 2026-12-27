use std::path::Path;

use flux_mux::{Mux, Tab};
use flux_paneframe::HiddenBytes;

use super::Sidebar;
use crate::constants::PAGE_NAME;
use crate::frames::Frames;
use crate::one_line::path_said;

// The tabs that have rows, each with its number in the mux: all of them,
// but while the search field has the keys and words in it. Then a tab has a
// row where every word typed is in its folder's path, the command that runs in it,
// the title its program set or its branch, whatever the case. So `orbit
// vim` finds the tab where vim runs in `orbit`.
//
// Only while the field has the keys: a row left out with nothing on screen
// to say why would be a tab lost. It is worked out at each draw and each
// hit, from the same words, so a press lands on the row that is drawn.
pub(super) fn listed<'a>(
    sidebar: &Sidebar,
    tabs: &'a Mux,
    frames: &dyn Frames,
    home: Option<&Path>,
) -> Vec<(usize, &'a Tab)> {
    let words = looked_for(sidebar);
    let numbered = tabs.tabs().iter().enumerate();
    numbered
        .filter(|(_, tab)| {
            words.is_empty() || {
                let said = said(tab, frames, home);
                words.iter().all(|word| said.contains(word))
            }
        })
        .collect()
}

// The words typed, in small letters. None while nothing is searched.
pub(super) fn looked_for(sidebar: &Sidebar) -> Vec<String> {
    if !sidebar.search.focused() {
        return Vec::new();
    }
    let words = sidebar.search.text().split_whitespace();
    words.map(str::to_lowercase).collect()
}

// All a tab can be found by, in small letters, a line each so that no word
// is found across two. A tab that holds the settings page is found by the
// page's name.
fn said(tab: &Tab, frames: &dyn Frames, home: Option<&Path>) -> String {
    if frames.page(tab.focus()).is_some() {
        return PAGE_NAME.to_lowercase();
    }
    let says = frames.row(tab);
    // As it is said everywhere, from home: so the name of whose home it is
    // finds no tab.
    let folder = tab.focused().and_then(|pane| pane.folder());
    let folder = folder.map(|folder| path_said(folder, home));
    let text = |bytes: Option<&HiddenBytes>| {
        bytes.map(|bytes| String::from_utf8_lossy(bytes.as_bytes()).into_owned())
    };
    let parts = [
        Some(tab.title(home)),
        folder,
        text(says.title.as_ref()),
        text(says.command.as_ref()),
        text(says.branch.as_ref()),
    ];
    let lines: Vec<String> = parts.into_iter().flatten().collect();
    lines.join("\n").to_lowercase()
}
