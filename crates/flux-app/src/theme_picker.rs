//! The theme picker: a list of themes to move through, each shown in
//! the live window as it is highlighted. Pure state and the panel to
//! draw; `app/overlays.rs` opens it, applies the previews, and keeps
//! or puts back the theme when it closes.

use flux_renderer::{OverlayPanel, OverlayRow, OverlaySection};
use flux_types::ResolvedTheme;

use crate::palette::{moved, rank};
use crate::theme::Themes;

/// One theme on the list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    /// The name the config holds for it.
    pub name: String,
    /// The name to show.
    pub title: String,
    /// False for a theme from the user's folder.
    pub built_in: bool,
    pub theme: ResolvedTheme,
    /// What was wrong in its file, if anything.
    pub problems: Vec<String>,
}

/// The picker while it is open.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ThemePicker {
    pub query: String,
    pub selected: usize,
    /// Every theme that loaded, in list order.
    pub entries: Vec<Entry>,
    /// Themes in the folder that would not load at all, with why.
    pub unusable: Vec<String>,
    /// The theme named in the config when the picker opened.
    pub current: Option<String>,
    /// True until the user moves or types, when the theme in use is
    /// not on the list (colors set in the config itself, or a theme
    /// that would not load). Nothing is highlighted then, so that
    /// opening the picker does not by itself change the window.
    pub untouched: bool,
}

impl ThemePicker {
    /// A picker over every theme `themes` can load, with the one
    /// called `current` highlighted to begin with.
    pub(crate) fn open(themes: &Themes, current: Option<&str>) -> Self {
        let built_in = crate::theme::BUILT_IN.len();
        let mut entries = Vec::new();
        let mut unusable = Vec::new();
        for (index, name) in themes.names().into_iter().enumerate() {
            match themes.load(&name) {
                Ok(loaded) => entries.push(Entry {
                    name,
                    title: loaded.title,
                    built_in: index < built_in,
                    theme: loaded.theme,
                    problems: loaded.problems,
                }),
                Err(e) => unusable.push(format!("{e:#}")),
            }
        }
        let on_list = current.and_then(|current| {
            entries
                .iter()
                .position(|entry| entry.name.eq_ignore_ascii_case(current))
        });
        Self {
            query: String::new(),
            selected: on_list.unwrap_or(0),
            entries,
            unusable,
            current: current.map(str::to_string),
            untouched: on_list.is_none(),
        }
    }

    /// Read the themes again (a file changed while the picker was
    /// open), keeping what was typed and, where it still exists, the
    /// highlighted theme.
    pub(crate) fn reload(&mut self, themes: &Themes, current: Option<&str>) {
        let picked = self.picked().map(|entry| entry.name.clone());
        let fresh = Self::open(themes, current);
        self.entries = fresh.entries;
        self.unusable = fresh.unusable;
        self.current = fresh.current;
        let results = self.results();
        let kept = picked.and_then(|name| results.iter().position(|entry| entry.name == name));
        let last = results.len().saturating_sub(1);
        self.selected = kept.unwrap_or_else(|| self.selected.min(last));
    }

    /// The themes matching what was typed (as the palette matches:
    /// [`rank`]), best first; all of them,
    /// in list order, with nothing typed.
    pub(crate) fn results(&self) -> Vec<&Entry> {
        if self.query.trim().is_empty() {
            return self.entries.iter().collect();
        }
        let mut scored: Vec<((bool, i32), usize, &Entry)> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(order, entry)| {
                // Either name will do: "latte", or "catppuccin-l".
                let best = rank(&self.query, &entry.title).max(rank(&self.query, &entry.name));
                best.map(|rank| (rank, order, entry))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, _, entry)| entry).collect()
    }

    /// The highlighted theme: the one on show, and the one Enter keeps.
    pub(crate) fn picked(&self) -> Option<&Entry> {
        if self.untouched {
            return None;
        }
        self.results().get(self.selected).copied()
    }

    pub(crate) fn type_text(&mut self, text: &str) {
        self.query.push_str(text);
        self.selected = 0;
        self.untouched = false;
    }

    pub(crate) fn backspace(&mut self) {
        self.query.pop();
        self.selected = 0;
        self.untouched = false;
    }

    /// Put the highlight on result `index`, or the last if there
    /// are fewer.
    pub(crate) fn select(&mut self, index: usize) {
        self.untouched = false;
        self.selected = index.min(self.results().len().saturating_sub(1));
    }

    /// Move the highlight, stopping at both ends. The first move in
    /// a picker with nothing highlighted lands on the first theme.
    pub(crate) fn step(&mut self, by: i32) {
        if std::mem::take(&mut self.untouched) {
            self.selected = 0;
            return;
        }
        let last = self.results().len().saturating_sub(1);
        self.selected = moved(self.selected, by, last);
    }

    /// The panel to draw, showing at most `capacity` themes.
    pub(crate) fn panel(&self, capacity: usize) -> OverlayPanel {
        let results = self.results();
        let capacity = capacity.max(1);
        let selected = self.selected.min(results.len().saturating_sub(1));
        let first = (selected + 1).saturating_sub(capacity);
        let hint = |entry: &Entry| {
            let mut hint = String::new();
            if self
                .current
                .as_deref()
                .is_some_and(|current| current.eq_ignore_ascii_case(&entry.name))
            {
                hint.push_str("in use · ");
            }
            hint.push_str(if entry.built_in { "built in" } else { "yours" });
            hint
        };
        let rows: Vec<OverlayRow> = results
            .iter()
            .skip(first)
            .take(capacity)
            .map(|entry| OverlayRow {
                label: entry.title.clone(),
                hint: hint(entry),
            })
            .collect();
        let footer = self.footer(&results, selected);
        let widest_row = self
            .entries
            .iter()
            .map(|entry| entry.title.chars().count() + 3 + "in use · built in".len())
            .max()
            .unwrap_or(0);
        OverlayPanel {
            title: "Change theme".into(),
            query: Some(self.query.clone()),
            selected: (!results.is_empty() && !self.untouched).then_some(selected - first),
            sections: vec![OverlaySection {
                heading: None,
                rows,
            }],
            columns: 1,
            footer,
            min_column_cells: widest_row.max(60),
            // The window behind is the preview: leave it undimmed.
            clear_backdrop: true,
            menu_at: None,
        }
    }

    /// The line under the list: a fault in the highlighted theme's
    /// file, or else where the highlight is and what the keys do.
    fn footer(&self, results: &[&Entry], selected: usize) -> String {
        // A fault in the highlighted theme's file takes the footer:
        // it is what the user is looking at.
        let fault = results
            .get(selected)
            .and_then(|entry| entry.problems.first())
            .or_else(|| self.unusable.first().filter(|_| results.is_empty()));
        let fault = fault.filter(|_| !self.untouched);
        match (fault, results.is_empty()) {
            (Some(fault), _) => fault.chars().take(70).collect(),
            (None, true) => "No matching theme · Esc closes".to_string(),
            (None, false) if self.untouched => {
                format!("{} themes · arrows preview · Esc closes", results.len())
            }
            (None, false) => format!(
                "{} of {} · Enter keeps · Esc puts back",
                selected + 1,
                results.len()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picker(current: Option<&str>) -> ThemePicker {
        ThemePicker::open(&Themes::built_in(), current)
    }

    #[test]
    fn opens_on_the_theme_in_use_with_every_theme_listed() {
        let picker = picker(Some("catppuccin-mocha"));
        assert_eq!(picker.entries.len(), crate::theme::BUILT_IN.len());
        assert_eq!(picker.picked().unwrap().name, "catppuccin-mocha");
        let panel = picker.panel(10);
        assert_eq!(panel.title, "Change theme");
        assert!(panel.clear_backdrop, "the window behind is the preview");
        let rows = &panel.sections[0].rows;
        assert_eq!(rows[0].label, "Tokyo Night Storm");
        assert_eq!(rows[0].hint, "built in");
        assert_eq!(rows[4].label, "Catppuccin Mocha");
        assert_eq!(rows[4].hint, "in use · built in");
        assert_eq!(panel.selected, Some(4));
        let built_in = crate::theme::BUILT_IN.len();
        assert_eq!(
            panel.footer,
            format!("5 of {built_in} · Enter keeps · Esc puts back")
        );
    }

    /// No theme named in the config (its colors are the config's
    /// own): nothing is highlighted until the first move, which
    /// lands on the first theme.
    #[test]
    fn with_no_theme_named_nothing_is_highlighted_until_the_first_move() {
        let built_in = crate::theme::BUILT_IN.len();
        let mut unnamed = ThemePicker::open(&Themes::built_in(), None);
        assert_eq!(unnamed.picked(), None);
        assert_eq!(unnamed.panel(10).selected, None);
        assert_eq!(
            unnamed.panel(10).footer,
            format!("{built_in} themes · arrows preview · Esc closes")
        );
        unnamed.step(1);
        assert_eq!(unnamed.picked().unwrap().name, "tokyo-night-storm");
        unnamed.step(1);
        assert_eq!(unnamed.picked().unwrap().name, "tokyo-night");
    }

    #[test]
    fn typing_narrows_the_list_by_either_name() {
        let mut picker = picker(Some("tokyo-night-storm"));
        picker.type_text("latte");
        assert_eq!(picker.picked().unwrap().name, "catppuccin-latte");
        assert_eq!(picker.results().len(), 1);
        picker.backspace();
        picker.backspace();
        picker.backspace();
        picker.backspace();
        picker.backspace();
        picker.type_text("day");
        assert_eq!(picker.picked().unwrap().title, "Tokyo Night Day");
        picker.type_text("zzz");
        assert_eq!(picker.picked(), None);
        let panel = picker.panel(10);
        assert_eq!(panel.selected, None);
        assert_eq!(panel.footer, "No matching theme · Esc closes");
    }

    /// The words typed may come in any order, as in the palette; a
    /// theme with them in the order typed comes first.
    #[test]
    fn the_words_typed_match_in_any_order() {
        let found = |query: &str| {
            let mut picker = picker(Some("tokyo-night-storm"));
            picker.type_text(query);
            let titles: Vec<String> = picker
                .results()
                .iter()
                .map(|entry| entry.title.clone())
                .collect();
            titles
        };
        assert_eq!(found("storm tokyo"), ["Tokyo Night Storm"]);
        assert_eq!(found("latte catppuccin"), ["Catppuccin Latte"]);
        assert_eq!(found("day night"), ["Tokyo Night Day"]);
        assert_eq!(found("storm zzz"), [""; 0]);
        // In order first: "Tokyo Night" has `night to` only as words
        // out of order, "Tokyo Night Storm" has it in order
        // (nighT stOrm).
        let both = found("night to");
        assert_eq!(both[0], "Tokyo Night Storm");
        assert!(both.contains(&"Tokyo Night".to_string()), "{both:?}");
    }

    #[test]
    fn the_highlight_stops_at_both_ends_and_the_list_scrolls_with_it() {
        let mut picker = picker(Some("tokyo-night-storm"));
        picker.step(-3);
        assert_eq!(picker.selected, 0);
        picker.step(99);
        assert_eq!(picker.selected, crate::theme::BUILT_IN.len() - 1);
        let panel = picker.panel(2);
        assert_eq!(panel.sections[0].rows.len(), 2);
        let last = &picker.entries.last().unwrap().title;
        assert_eq!(&panel.sections[0].rows[1].label, last);
        assert_eq!(panel.selected, Some(1));
    }

    #[test]
    fn a_users_theme_is_marked_as_theirs_and_its_fault_shown() {
        let dir = std::env::temp_dir().join(format!("flux-picker-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("paper.toml"),
            "name = \"Paper\"\nbackground = \"#fafafa\"\nforeground = \"#111111\"\nred = \"tomato\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("broken.toml"), "background = \"black\"\n").unwrap();
        let mut picker = ThemePicker::open(&Themes::with_dir(dir.clone()), Some("paper"));
        assert_eq!(picker.picked().unwrap().title, "Paper");
        assert_eq!(picker.entries.len(), crate::theme::BUILT_IN.len() + 1);
        assert_eq!(picker.unusable.len(), 1, "broken.toml is not offered");
        let panel = picker.panel(picker.entries.len());
        assert_eq!(
            panel.sections[0].rows[crate::theme::BUILT_IN.len()].hint,
            "in use · yours"
        );
        assert!(
            panel.footer.starts_with("`red`: \"tomato\" is not a color"),
            "{}",
            panel.footer
        );
        // With nothing matching, the file that would not load is why.
        picker.type_text("broken");
        assert!(
            picker.panel(10).footer.starts_with("theme broken: "),
            "{}",
            picker.panel(10).footer
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
