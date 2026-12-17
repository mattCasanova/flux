//! What the shortcut cheat sheet, the command palette and the menus
//! hung from a thing (the sidebar plus's among them) show.
//!
//! Pure functions from the action registry and the live keymap to an
//! [`OverlayPanel`]; the renderer draws it, `app/overlays.rs` handles
//! the keys. Nothing here touches the window, so all of it is tested.

use flux_renderer::{OverlayPanel, OverlayRow, OverlaySection};
use flux_types::num;

use crate::cards::COLUMN_KEYS;
use crate::keys::{Action, Category, Keymap};

mod block_menu;
mod menu;
mod plus_menu;

pub(crate) use block_menu::{BlockCommand, block_menu};
pub(crate) use menu::{Menu, MenuCommand};
pub(crate) use plus_menu::plus_menu;

/// Shown where an action has no chord bound.
const UNBOUND: &str = "—";

/// Order the groups appear in.
const CATEGORIES: [Category; 7] = [
    Category::Tabs,
    Category::Groups,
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

/// The nine go-to-group actions as one row, "Go to group 1–9":
/// `Cmd+1 … Cmd+9` when they are bound in the obvious run, else just
/// the first one's chord.
fn groups_row(keymap: &Keymap) -> OverlayRow {
    let [one, .., ninth] = Action::GROUPS;
    let (first, last) = (hint(keymap, one), hint(keymap, ninth));
    OverlayRow {
        label: format!("{}–9", one.info().label),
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
                match action.group_index() {
                    Some(0) => rows.push(groups_row(keymap)),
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
    sections.push(OverlaySection {
        heading: Some("Changes column".into()),
        rows: column_rows(),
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
        menu_at: None,
    }
}

/// The changes column's own keys, one row for each thing they do, its
/// keys joined: "j / Down".
fn column_rows() -> Vec<OverlayRow> {
    let mut rows: Vec<OverlayRow> = Vec::new();
    for (key, _, what) in COLUMN_KEYS {
        match rows.iter_mut().find(|row| row.label == *what) {
            Some(row) => {
                row.hint.push_str(" / ");
                row.hint.push_str(key);
            }
            None => rows.push(OverlayRow {
                label: (*what).into(),
                hint: (*key).into(),
            }),
        }
    }
    rows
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
    /// last word of "Previous tab" but not of "Move tab up".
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

/// How well `query` matches `label`, the greater the better; `None`
/// when it does not match.
///
/// A label that has the query's characters in the order typed ranks
/// by [`score`], as `true`: ahead of every label that does not. One
/// that does not still matches when each word of the query is found
/// in it, in any order and each with letters of its own (`theme
/// change` finds "Change theme"); it ranks by the sum of the words'
/// scores, as `false`.
pub(crate) fn rank(query: &str, label: &str) -> Option<(bool, i32)> {
    if let Some(points) = score(query, label) {
        return Some((true, points));
    }
    if !words_fit_apart(query, label) {
        return None;
    }
    let words: Option<i32> = query
        .split_whitespace()
        .map(|word| score(word, label))
        .sum();
    words.map(|points| (false, points))
}

/// Whether every word of `query` can be found in `label` with
/// letters of its own, so that a word typed twice needs its letters
/// twice (`the the` is not "Change theme").
///
/// The longest word is placed first, each on the first letters left
/// that spell it. That is not every way of placing them: a query
/// could be turned down that a cleverer placing would fit. It errs
/// to the side of not matching.
fn words_fit_apart(query: &str, label: &str) -> bool {
    let label: Vec<char> = label.to_lowercase().chars().collect();
    let query = query.to_lowercase();
    let mut words: Vec<&str> = query.split_whitespace().collect();
    words.sort_by_key(|word| std::cmp::Reverse(word.chars().count()));
    let mut taken = vec![false; label.len()];
    words.iter().all(|word| {
        let mut free = label
            .iter()
            .zip(taken.iter_mut())
            .filter(|(_, taken)| !**taken);
        word.chars().all(|wanted| {
            free.by_ref()
                .find(|(c, _)| **c == wanted)
                .map(|(_, taken)| *taken = true)
                .is_some()
        })
    })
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
    /// Actions matching the query ([`rank`]), best first. With nothing typed:
    /// everything in registry order, minus go-to-group 2–9 (nine rows
    /// of the same thing) and the palette itself.
    pub(crate) fn results(&self) -> Vec<Action> {
        let candidates = Action::ALL.iter().copied().filter(|action| {
            *action != Action::CommandPalette
                && (!self.pty_owns_keyboard || action.allowed_in_raw())
        });
        if self.query.trim().is_empty() {
            return candidates
                .filter(|action| action.group_index().is_none_or(|index| index == 0))
                .collect();
        }
        let mut scored: Vec<((bool, i32), usize, Action)> = candidates
            .enumerate()
            .filter_map(|(order, action)| {
                rank(&self.query, action.info().label).map(|s| (s, order, action))
            })
            .collect();
        // Best rank first; registry order breaks ties.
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
            menu_at: None,
        }
    }
}

#[cfg(test)]
mod tests;
