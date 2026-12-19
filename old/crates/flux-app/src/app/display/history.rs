//! What the history panel shows: the commands around the one the
//! arrows stand on, or the ones a search matches.

/// How many commands the history panel shows at once, at most.
const HISTORY_ROWS: usize = 9;

/// The history panel for an editor that is walking back through its
/// history: the commands around the one it stands on, oldest first,
/// each with when it ran. `None` when a new command is being typed,
/// and when `fit` (how many commands' rows fit above the input bar)
/// is none.
///
/// The newest commands are shown until the walk goes above them;
/// then the list moves with it, the command stood on at the top.
pub(super) fn history_panel(
    editor: &flux_input::InputEditor,
    x: f32,
    bottom: f32,
    width: f32,
    fit: usize,
) -> Option<(flux_renderer::HistoryPanel, Vec<usize>)> {
    let history = editor.history();
    let at = editor.history_cursor();
    if editor.search_query().is_none() && at.is_none() {
        return None;
    }
    let shown = HISTORY_ROWS.min(fit);
    if shown == 0 {
        return None;
    }
    let (places, title) = history_on_offer(editor);
    let hints = history_hints(editor.search_query().is_some());
    let stood_on = at.and_then(|at| places.iter().position(|place| *place == at));
    let first = stood_on
        .unwrap_or(places.len())
        .min(places.len().saturating_sub(shown));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let title = counted(title, stood_on, shown, places.len());
    let on_screen = || places.iter().skip(first).take(shown).copied();
    let rows = on_screen()
        .map(|index| flux_renderer::HistoryRow {
            command: history.get(index).unwrap_or_default(),
            when: history
                .at(index)
                .map(|then| flux_input::history::ago(then, now))
                .unwrap_or_default(),
        })
        .collect();
    Some((
        flux_renderer::HistoryPanel {
            x,
            bottom,
            width,
            title,
            rows,
            selected: stood_on.map(|at| at - first),
            hints,
        },
        on_screen().collect(),
    ))
}

/// `title` with how far back the walk is, when there are more
/// commands than the `shown` rows: "HISTORY · 3 of 120", the newest
/// being 1, or only how many there are while none is stood on. As
/// the completion menu says it under its rows.
pub(super) fn counted(title: String, stood_on: Option<usize>, shown: usize, all: usize) -> String {
    if all <= shown {
        return title;
    }
    match stood_on {
        Some(at) => format!("{title} · {} of {all}", all.saturating_sub(at)),
        None => format!("{title} · {all}"),
    }
}

/// The commands on offer, as places in the history, and the panel's
/// title: every command, or, in a search, the ones that match.
fn history_on_offer(editor: &flux_input::InputEditor) -> (Vec<usize>, String) {
    let history = editor.history();
    let Some(query) = editor.search_query() else {
        return ((history.first()..history.end()).collect(), "HISTORY".into());
    };
    // Less any dropped for age since the search was made.
    let places = editor
        .search_matches()
        .iter()
        .copied()
        .filter(|place| *place >= history.first())
        .collect();
    let title = match (query.is_empty(), editor.search_matches().is_empty()) {
        (true, _) => "HISTORY · type to search".into(),
        (false, false) => format!("HISTORY · {query}"),
        (false, true) => format!("HISTORY · {query} · nothing matches"),
    };
    (places, title)
}

/// The keys named along the bottom of the history panel.
fn history_hints(searching: bool) -> Vec<flux_renderer::KeyHint> {
    let hint = |keys: &[&str], does: &str| flux_renderer::KeyHint {
        keys: keys.iter().map(ToString::to_string).collect(),
        does: does.into(),
    };
    let mut hints = vec![
        hint(&["↑", "↓"], "to navigate"),
        hint(&["enter"], "to run"),
        hint(&["esc"], "to dismiss"),
    ];
    if !searching {
        hints.push(hint(&["ctrl", "R"], "to search"));
    }
    hints
}
