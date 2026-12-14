//! The theme picker: a list of themes to move through, each shown in
//! the live window as it is highlighted. Pure state and the panel to
//! draw; `app/overlays.rs` opens it, applies the previews, and keeps
//! or puts back the theme when it closes.

use flux_renderer::{OverlayPanel, OverlayRow, OverlaySection};
use flux_types::ResolvedTheme;

use crate::palette::score;
use crate::theme::Themes;

/// One theme on the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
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
pub struct ThemePicker {
    pub query: String,
    pub selected: usize,
    /// Every theme that loaded, in list order.
    pub entries: Vec<Entry>,
    /// Themes in the folder that would not load at all, with why.
    pub unusable: Vec<String>,
    /// The theme named in the config when the picker opened.
    pub current: Option<String>,
}

impl ThemePicker {
    /// A picker over every theme `themes` can load, with the one
    /// called `current` highlighted to begin with.
    pub fn open(themes: &Themes, current: Option<&str>) -> Self {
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
        let selected = current
            .and_then(|current| {
                entries
                    .iter()
                    .position(|entry| entry.name.eq_ignore_ascii_case(current))
            })
            .unwrap_or(0);
        Self {
            query: String::new(),
            selected,
            entries,
            unusable,
            current: current.map(str::to_string),
        }
    }

    /// The themes matching what was typed, best first; all of them,
    /// in list order, with nothing typed.
    pub fn results(&self) -> Vec<&Entry> {
        if self.query.trim().is_empty() {
            return self.entries.iter().collect();
        }
        let mut scored: Vec<(i32, usize, &Entry)> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(order, entry)| {
                // Either name will do: "latte", or "catppuccin-l".
                let best = score(&self.query, &entry.title).max(score(&self.query, &entry.name));
                best.map(|score| (score, order, entry))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, _, entry)| entry).collect()
    }

    /// The highlighted theme: the one on show, and the one Enter keeps.
    pub fn picked(&self) -> Option<&Entry> {
        self.results().get(self.selected).copied()
    }

    pub fn type_text(&mut self, text: &str) {
        self.query.push_str(text);
        self.selected = 0;
    }

    pub fn backspace(&mut self) {
        self.query.pop();
        self.selected = 0;
    }

    /// Move the highlight, stopping at both ends.
    pub fn step(&mut self, by: i32) {
        let last = self.results().len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(by as isize).min(last);
    }

    /// The panel to draw, showing at most `capacity` themes.
    pub fn panel(&self, capacity: usize) -> OverlayPanel {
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
        // A fault in the highlighted theme's file takes the footer:
        // it is what the user is looking at.
        let fault = results
            .get(selected)
            .and_then(|entry| entry.problems.first())
            .or(self.unusable.first().filter(|_| results.is_empty()));
        let footer = match (fault, results.is_empty()) {
            (Some(fault), _) => fault.chars().take(70).collect(),
            (None, true) => "No matching theme · Esc closes".to_string(),
            (None, false) => format!(
                "{} of {} · Enter keeps · Esc puts back",
                selected + 1,
                results.len()
            ),
        };
        let widest_row = self
            .entries
            .iter()
            .map(|entry| entry.title.chars().count() + 3 + "in use · built in".len())
            .max()
            .unwrap_or(0);
        OverlayPanel {
            title: "Change theme".into(),
            query: Some(self.query.clone()),
            selected: (!results.is_empty()).then_some(selected - first),
            sections: vec![OverlaySection {
                heading: None,
                rows,
            }],
            columns: 1,
            footer,
            min_column_cells: widest_row.max(44),
            // The window behind is the preview: leave it undimmed.
            clear_backdrop: true,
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
        assert_eq!(rows[3].label, "Catppuccin Mocha");
        assert_eq!(rows[3].hint, "in use · built in");
        assert_eq!(panel.selected, Some(3));
        assert_eq!(panel.footer, "4 of 5 · Enter keeps · Esc puts back");
        // No theme named in the config: the list starts at the top.
        assert_eq!(ThemePicker::open(&Themes::built_in(), None).selected, 0);
    }

    #[test]
    fn typing_narrows_the_list_by_either_name() {
        let mut picker = picker(None);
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

    #[test]
    fn the_highlight_stops_at_both_ends_and_the_list_scrolls_with_it() {
        let mut picker = picker(None);
        picker.step(-3);
        assert_eq!(picker.selected, 0);
        picker.step(99);
        assert_eq!(picker.selected, 4);
        let panel = picker.panel(2);
        assert_eq!(panel.sections[0].rows.len(), 2);
        assert_eq!(panel.sections[0].rows[1].label, "Catppuccin Latte");
        assert_eq!(panel.selected, Some(1));
    }

    #[test]
    fn a_users_theme_is_marked_as_theirs_and_its_fault_shown() {
        let dir = std::env::temp_dir().join(format!("flux-picker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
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
        let panel = picker.panel(10);
        assert_eq!(panel.sections[0].rows[5].hint, "in use · yours");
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
