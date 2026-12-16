//! What the shortcut cheat sheet and the command palette show.
//!
//! Pure functions from the action registry and the live keymap to an
//! [`OverlayPanel`]; the renderer draws it, `app/overlays.rs` handles
//! the keys. Nothing here touches the window, so all of it is tested.

use flux_renderer::{OverlayPanel, OverlayRow, OverlaySection};
use flux_types::num;

use crate::keys::{Action, Category, Keymap};

/// Shown where an action has no chord bound.
const UNBOUND: &str = "—";

/// Order the groups appear in.
const CATEGORIES: [Category; 6] = [
    Category::Tabs,
    Category::Panes,
    Category::Blocks,
    Category::Edit,
    Category::Scroll,
    Category::View,
];

/// Keys that are not in `[keys]` because they are the input box's own
/// editing keys. Listed so the sheet is the whole picture.
const FIXED_KEYS: [(&str, &str); 6] = [
    ("Run command", "Enter"),
    ("New line", "Shift+Enter"),
    ("Complete path", "Tab"),
    ("Previous / next command", "Up / Down"),
    ("Clear selection or block highlight", "Esc"),
    ("Select text in a full-screen app", "Shift+drag"),
];

fn hint(keymap: &Keymap, action: Action) -> String {
    keymap
        .chord_label(action)
        .unwrap_or_else(|| UNBOUND.to_string())
}

/// The nine go-to-tab actions as one row: `Cmd+1 … Cmd+9` when they
/// are bound in the obvious run, else just the first one's chord.
fn tabs_row(keymap: &Keymap) -> OverlayRow {
    let first = hint(keymap, Action::TABS[0]);
    let last = hint(keymap, Action::TABS[8]);
    OverlayRow {
        label: "Go to tab 1–9".into(),
        hint: if first == UNBOUND || last == UNBOUND {
            first
        } else {
            format!("{first} … {last}")
        },
    }
}

/// Every action with its current chord, grouped, in two columns.
pub(crate) fn cheat_sheet(keymap: &Keymap) -> OverlayPanel {
    let mut sections: Vec<OverlaySection> = CATEGORIES
        .iter()
        .map(|category| {
            let mut rows = Vec::new();
            for action in Action::ALL {
                let info = action.info();
                if info.category != *category {
                    continue;
                }
                match action.tab_index() {
                    Some(0) => rows.push(tabs_row(keymap)),
                    Some(_) => {}
                    None => rows.push(OverlayRow {
                        label: info.label.into(),
                        hint: hint(keymap, *action),
                    }),
                }
            }
            OverlaySection {
                heading: Some(category.label().into()),
                rows,
            }
        })
        .filter(|section| !section.rows.is_empty())
        .collect();
    sections.push(OverlaySection {
        heading: Some("Input box".into()),
        rows: FIXED_KEYS
            .iter()
            .map(|(label, keys)| OverlayRow {
                label: (*label).into(),
                hint: (*keys).into(),
            })
            .collect(),
    });

    let palette = hint(keymap, Action::CommandPalette);
    OverlayPanel {
        title: "Keyboard shortcuts".into(),
        query: None,
        sections,
        selected: None,
        columns: 2,
        footer: format!("Esc closes · {palette} runs any of these by name · rebind in [keys]"),
        min_column_cells: 0,
        clear_backdrop: false,
    }
}

/// How well `query` matches `label`, higher is better; `None` when it
/// does not match. Every query character must appear in order
/// (case-insensitive, spaces ignored).
///
/// The best alignment is scored, not the leftmost: `tab` in "Next tab"
/// is the word `tab`, not the `t` of "Next". Characters in a row and
/// matches at the start of a word score higher, and a match at the
/// very start of the label highest — so `sr` finds "Split right" and
/// `scroll` puts the scroll actions ahead of "Find in scrollback".
pub(crate) fn score(query: &str, label: &str) -> Option<i32> {
    const MATCH: i32 = 1;
    const WORD_START: i32 = 8;
    const LABEL_START: i32 = 3;
    /// Worth more than a word start, so a typed prefix (`co` → "Copy")
    /// beats the same letters read as initials ("Copy last block
    /// Output").
    const IN_A_ROW: i32 = 9;
    /// The match runs to the end of the label: `tab` is the whole
    /// last word of "Previous tab" but not of "Go to tab 1".
    const LABEL_END: i32 = 2;

    let label: Vec<char> = label.to_lowercase().chars().collect();
    let query: Vec<char> = query
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    // Among equal matches the shorter label is the closer one.
    let finish = |points: i32| points * 100 - num::i32_from_usize(label.len());
    let Some((first, rest)) = query.split_first() else {
        return Some(finish(0));
    };
    if label.is_empty() {
        return None;
    }

    // What a match at each position of the label is worth.
    let mut previous: Option<char> = None;
    let worth: Vec<i32> = label
        .iter()
        .map(|c| {
            let start = match previous.replace(*c) {
                None => WORD_START + LABEL_START,
                Some(' ') => WORD_START,
                Some(_) => 0,
            };
            MATCH + start
        })
        .collect();
    // best[j]: the best score with the current query character matched
    // at label position j.
    let mut best: Vec<Option<i32>> = label
        .iter()
        .zip(&worth)
        .map(|(c, worth)| (c == first).then_some(*worth))
        .collect();
    for wanted in rest {
        // Best score among positions before j, kept as we sweep.
        let mut before: Option<i32> = None;
        // The score at the position just before j.
        let mut left: Option<i32> = None;
        let next: Vec<Option<i32>> = label
            .iter()
            .zip(&worth)
            .zip(&best)
            .map(|((c, worth), here)| {
                before = before.max(left);
                let adjacent = left.map(|s| s + IN_A_ROW);
                left = *here;
                if c != wanted {
                    return None;
                }
                before.max(adjacent).map(|previous| previous + worth)
            })
            .collect();
        best = next;
    }
    let last = label.len() - 1;
    best.into_iter()
        .enumerate()
        .filter_map(|(j, s)| s.map(|s| if j == last { s + LABEL_END } else { s }))
        .max()
        .map(finish)
}

/// Row `at` moved by `by` rows: never before the first, never past
/// `last`.
pub(crate) fn moved(at: usize, by: i32, last: usize) -> usize {
    let Ok(by) = isize::try_from(by) else {
        log::error!("a move of {by} rows does not fit an isize; the row stays where it is");
        return at.min(last);
    };
    at.saturating_add_signed(by).min(last)
}

/// The palette's own state: what was typed and which result is picked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Palette {
    pub query: String,
    pub selected: usize,
    /// A program (vim, a running command) owns the keyboard, so the
    /// input box is not in play: actions that only work at the prompt
    /// are left out, exactly as their chords are ignored there.
    pub pty_owns_keyboard: bool,
}

impl Palette {
    /// Actions matching the query, best first. With nothing typed:
    /// everything in registry order, minus go-to-tab 2–9 (nine rows of
    /// the same thing) and the palette itself.
    pub(crate) fn results(&self) -> Vec<Action> {
        let candidates = Action::ALL.iter().copied().filter(|action| {
            *action != Action::CommandPalette
                && (!self.pty_owns_keyboard || action.allowed_in_raw())
        });
        if self.query.trim().is_empty() {
            return candidates
                .filter(|action| action.tab_index().is_none_or(|index| index == 0))
                .collect();
        }
        let mut scored: Vec<(i32, usize, Action)> = candidates
            .enumerate()
            .filter_map(|(order, action)| {
                score(&self.query, action.info().label).map(|s| (s, order, action))
            })
            .collect();
        // Best score first; registry order breaks ties.
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, _, action)| action).collect()
    }

    /// The action Enter would run.
    pub(crate) fn picked(&self) -> Option<Action> {
        self.results().get(self.selected).copied()
    }

    pub(crate) fn type_text(&mut self, text: &str) {
        self.query.push_str(text);
        self.selected = 0;
    }

    pub(crate) fn backspace(&mut self) {
        self.query.pop();
        self.selected = 0;
    }

    /// Put the highlight on result `index`, or the last if there
    /// are fewer.
    pub(crate) fn select(&mut self, index: usize) {
        self.selected = index.min(self.results().len().saturating_sub(1));
    }

    /// Move the highlight, stopping at both ends.
    pub(crate) fn step(&mut self, by: i32) {
        let last = self.results().len().saturating_sub(1);
        self.selected = moved(self.selected, by, last);
    }

    /// The panel to draw, showing at most `capacity` results. The
    /// window of results scrolls so the selection stays in view.
    pub(crate) fn panel(&self, keymap: &Keymap, capacity: usize) -> OverlayPanel {
        let results = self.results();
        let capacity = capacity.max(1);
        let selected = self.selected.min(results.len().saturating_sub(1));
        let first = (selected + 1).saturating_sub(capacity);
        let rows: Vec<OverlayRow> = results
            .iter()
            .skip(first)
            .take(capacity)
            .map(|action| OverlayRow {
                label: action.info().label.into(),
                hint: keymap.chord_label(*action).unwrap_or_default(),
            })
            .collect();
        let footer = if results.is_empty() {
            "No matching command · Esc closes".to_string()
        } else {
            format!(
                "{} of {} · Enter runs · Esc closes",
                selected + 1,
                results.len()
            )
        };
        // Wide enough for the widest row there could be, so the box
        // does not change width while typing.
        let widest_row = Action::ALL
            .iter()
            .map(|action| {
                let hint = keymap.chord_label(*action).unwrap_or_default();
                action.info().label.chars().count() + 3 + hint.chars().count()
            })
            .max()
            .unwrap_or(0);
        OverlayPanel {
            title: "Command palette".into(),
            query: Some(self.query.clone()),
            selected: (!results.is_empty()).then_some(selected - first),
            sections: vec![OverlaySection {
                heading: None,
                rows,
            }],
            columns: 1,
            footer,
            min_column_cells: widest_row,
            clear_backdrop: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keymap() -> Keymap {
        Keymap::defaults_for(true)
    }

    fn labels(actions: &[Action]) -> Vec<&'static str> {
        actions.iter().map(|a| a.info().label).collect()
    }

    #[test]
    fn cheat_sheet_lists_every_action_once_with_its_chord() {
        let sheet = cheat_sheet(&keymap());
        let rows: Vec<&OverlayRow> = sheet.sections.iter().flat_map(|s| &s.rows).collect();
        for action in Action::ALL {
            if action.tab_index().is_some() {
                continue;
            }
            let label = action.info().label;
            assert_eq!(
                rows.iter().filter(|r| r.label == label).count(),
                1,
                "{label}"
            );
        }
        let tabs: Vec<_> = rows
            .iter()
            .filter(|r| r.label.starts_with("Go to tab"))
            .collect();
        assert_eq!(tabs.len(), 1);
        let cmd = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Super"
        };
        assert_eq!(tabs[0].hint, format!("{cmd}+1 … {cmd}+9"));
        let split = rows.iter().find(|r| r.label == "Split right").unwrap();
        assert_eq!(split.hint, format!("{cmd}+Enter"));
        assert_eq!(sheet.columns, 2);
        assert!(sheet.query.is_none() && sheet.selected.is_none());
    }

    #[test]
    fn cheat_sheet_follows_rebinding_and_marks_unbound_actions() {
        let overrides = std::collections::HashMap::from([
            ("find".to_string(), "ctrl+alt+f".to_string()),
            ("undo".to_string(), String::new()),
            ("tab_1".to_string(), String::new()),
        ]);
        let sheet = cheat_sheet(&keymap().with_overrides(&overrides));
        let hint_of = |label: &str| {
            sheet
                .sections
                .iter()
                .flat_map(|s| &s.rows)
                .find(|r| r.label == label)
                .map(|r| r.hint.clone())
                .unwrap()
        };
        assert_eq!(hint_of("Find in scrollback"), "Ctrl+Alt+F");
        assert_eq!(hint_of("Undo"), UNBOUND);
        assert_eq!(hint_of("Go to tab 1–9"), UNBOUND);
    }

    #[test]
    fn cheat_sheet_groups_follow_category_order_and_end_with_fixed_keys() {
        let sheet = cheat_sheet(&keymap());
        let headings: Vec<_> = sheet
            .sections
            .iter()
            .map(|s| s.heading.clone().unwrap())
            .collect();
        assert_eq!(
            headings,
            [
                "Tabs",
                "Panes",
                "Blocks",
                "Edit",
                "Scroll",
                "View",
                "Input box"
            ]
        );
    }

    #[test]
    fn score_needs_every_character_in_order() {
        assert!(score("split", "Split right").is_some());
        assert!(score("sr", "Split right").is_some());
        assert!(score("SPLIT", "split down").is_some());
        assert!(score("tils", "Split right").is_none());
        assert!(score("splitx", "Split right").is_none());
        assert!(score("", "anything").is_some());
        assert!(score("new tab", "New tab").is_some(), "spaces are ignored");
        assert_eq!(score("x", ""), None, "nothing matches an empty label");
        assert!(score("", "").is_some());
    }

    /// Ranking over the real registry, for the words people will type.
    #[test]
    fn common_queries_rank_the_obvious_action_first() {
        let top = |query: &str| {
            let mut palette = Palette::default();
            palette.type_text(query);
            labels(&palette.results())
        };
        let scroll = top("scroll");
        assert!(scroll[0].starts_with("Scroll"), "{scroll:?}");
        let find = scroll
            .iter()
            .position(|l| *l == "Find in scrollback")
            .unwrap();
        assert_eq!(find, 4, "after the four scroll actions: {scroll:?}");

        let tab = top("tab");
        let go_to = tab.iter().position(|l| l.starts_with("Go to tab")).unwrap();
        for label in ["New tab", "Next tab", "Close tab", "Previous tab"] {
            let at = tab.iter().position(|l| *l == label).unwrap();
            assert!(at < go_to, "{label} below Go to tab: {tab:?}");
        }

        assert_eq!(top("sr")[0], "Split right");
        assert_eq!(top("copy")[0], "Copy");
        assert_eq!(top("paste")[0], "Paste");
        assert_eq!(top("find")[0], "Find in scrollback");
        assert_eq!(top("side")[0], "Toggle sidebar");
        assert_eq!(top("keys")[0], "Keyboard shortcuts");
        assert_eq!(top("close p")[0], "Close pane");
        // A prefix beats the same letters as initials.
        assert_eq!(top("co")[0], "Copy");
        assert_eq!(top("cl")[0], "Close tab");
        assert_eq!(top("next b")[0], "Select next block");
    }

    #[test]
    fn score_takes_the_best_alignment_not_the_leftmost() {
        // Leftmost would spend the `t` on "Next" and lose the run.
        assert_eq!(score("tab", "Next tab"), score("tab", "Pick tab"));
        assert!(score("tab", "Next tab").unwrap() > score("tab", "Text grab").unwrap());
    }

    /// With a program owning the keyboard the input box is out of
    /// play; the palette must not offer what the chords refuse.
    #[test]
    fn prompt_only_actions_are_hidden_while_a_program_owns_the_keyboard() {
        let mut palette = Palette {
            pty_owns_keyboard: true,
            ..Palette::default()
        };
        let offered = palette.results();
        assert!(!offered.is_empty());
        for action in &offered {
            assert!(action.allowed_in_raw(), "{action:?}");
        }
        assert!(offered.contains(&Action::Paste) && offered.contains(&Action::NewTab));
        palette.type_text("undo");
        assert_eq!(palette.picked(), None);
        palette.pty_owns_keyboard = false;
        assert_eq!(palette.picked(), Some(Action::Undo));
    }

    #[test]
    fn score_prefers_word_starts_and_runs() {
        let sr_split = score("sr", "Split right").unwrap();
        let sr_scroll = score("sr", "Scroll up one line");
        assert!(sr_scroll.is_none_or(|s| s < sr_split));
        // A contiguous run beats the same letters scattered.
        assert!(score("pas", "Paste").unwrap() > score("pas", "Previous tabs").unwrap_or(0));
        // Equal quality: the shorter label wins.
        assert!(score("copy", "Copy").unwrap() > score("copy", "Copy last block output").unwrap());
    }

    #[test]
    fn empty_query_lists_everything_but_the_palette_and_tabs_2_to_9() {
        let all = Palette::default().results();
        assert!(!all.contains(&Action::CommandPalette));
        assert!(all.contains(&Action::Tab1) && !all.contains(&Action::Tab2));
        assert!(all.contains(&Action::ShowShortcuts));
        assert_eq!(all.len(), Action::ALL.len() - 1 - 8);
        assert_eq!(all[0], Action::NewTab, "registry order");
    }

    #[test]
    fn typing_filters_ranks_and_resets_the_selection() {
        let mut palette = Palette::default();
        palette.step(3);
        assert_eq!(palette.selected, 3);
        palette.type_text("split");
        assert_eq!(palette.selected, 0);
        assert_eq!(labels(&palette.results()), ["Split down", "Split right"]);
        palette.type_text(" r");
        assert_eq!(labels(&palette.results()), ["Split right"]);
        assert_eq!(palette.picked(), Some(Action::SplitRight));
        palette.type_text("zzz");
        assert!(palette.results().is_empty());
        assert_eq!(palette.picked(), None);
        palette.backspace();
        assert_eq!(palette.query, "split rzz");
    }

    #[test]
    fn go_to_tab_n_is_reachable_by_typing() {
        let mut palette = Palette::default();
        palette.type_text("tab 7");
        assert_eq!(palette.picked(), Some(Action::Tab7));
    }

    #[test]
    fn step_clamps_at_both_ends() {
        let mut palette = Palette::default();
        palette.step(-5);
        assert_eq!(palette.selected, 0);
        palette.step(1000);
        assert_eq!(palette.selected, palette.results().len() - 1);
    }

    #[test]
    fn panel_scrolls_its_window_to_keep_the_selection_visible() {
        let mut palette = Palette::default();
        let total = palette.results().len();
        let panel = palette.panel(&keymap(), 5);
        assert_eq!(panel.sections[0].rows.len(), 5);
        assert_eq!(panel.selected, Some(0));
        assert_eq!(panel.sections[0].rows[0].label, "New tab");
        assert!(panel.footer.starts_with(&format!("1 of {total}")));

        palette.step(6);
        let panel = palette.panel(&keymap(), 5);
        assert_eq!(panel.selected, Some(4), "selection sits on the last row");
        let picked = palette.picked().unwrap().info().label;
        assert_eq!(panel.sections[0].rows[4].label, picked);
        assert_eq!(panel.query.as_deref(), Some(""));
    }

    #[test]
    fn panel_keeps_one_width_whatever_is_typed() {
        let mut palette = Palette::default();
        let empty = palette.panel(&keymap(), 5).min_column_cells;
        palette.type_text("copy");
        let typed = palette.panel(&keymap(), 5).min_column_cells;
        palette.type_text("zzzz");
        let none = palette.panel(&keymap(), 5).min_column_cells;
        assert!(empty > 0);
        assert_eq!((empty, empty), (typed, none));
    }

    /// Not an assertion — a camera. With `FLUX_SNAPSHOT_DIR` set (and
    /// a GPU), draws the real cheat sheet and palette to PNGs there so
    /// they can be looked at. Does nothing otherwise.
    #[test]
    fn snapshot_overlays_when_asked() {
        let Some(dir) = std::env::var_os("FLUX_SNAPSHOT_DIR").map(std::path::PathBuf::from) else {
            return;
        };
        let theme = flux_types::ResolvedTheme::default();
        let font = flux_renderer::TerminalFont {
            family: "Menlo",
            size: 28.0,
            line_height: 1.2,
        };
        let style = flux_renderer::GlyphStyle::Regular;
        let mut renderer = flux_renderer::Renderer::new_headless(2400, 1500, font, style)
            .expect("FLUX_SNAPSHOT_DIR is set, so a GPU is required");
        renderer.set_clear_color(theme.background);
        renderer.set_ui_theme(theme.ui);
        renderer.set_ui_scale(2.0);
        renderer.set_content_top(68.0);
        renderer.set_titlebar(68.0, 156.0);

        let shots: [(&str, OverlayPanel); 3] = [
            ("cheat-sheet", cheat_sheet(&keymap())),
            ("palette-empty", Palette::default().panel(&keymap(), 14)),
            ("palette-typed", {
                let mut palette = Palette::default();
                palette.type_text("pane");
                palette.step(1);
                palette.panel(&keymap(), 14)
            }),
        ];
        for (name, panel) in shots {
            renderer.set_overlay(Some(&panel));
            let path = dir.join(format!("{name}.png"));
            renderer
                .capture()
                .expect("capture")
                .write_png(&path)
                .expect("write png");
            eprintln!("wrote {}", path.display());
        }
    }

    #[test]
    fn panel_with_no_results_has_no_selection() {
        let mut palette = Palette::default();
        palette.type_text("qqqq");
        let panel = palette.panel(&keymap(), 5);
        assert!(panel.sections[0].rows.is_empty());
        assert_eq!(panel.selected, None);
        assert!(panel.footer.starts_with("No matching command"));
    }
}
