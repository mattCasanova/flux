//! Where a person is on the settings page: the section, the row and
//! how far it is scrolled.

use flux_renderer::{PageRow, PageView};
use flux_types::ResolvedTheme;

use crate::config::FluxConfig;
use crate::palette::moved;

use super::{Setting, sections};

/// Where the settings screen is: the section shown, the row the keys
/// are on, how far it is scrolled, and any text being typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SettingsState {
    pub section: usize,
    pub focus: Option<usize>,
    pub first_row: usize,
    /// The row whose text is being typed over, and the text so far.
    pub typing: Option<(Setting, String)>,
    /// All of the text being typed is selected: the next key typed
    /// replaces it. So it is when a number is first opened.
    pub all_selected: bool,
}

impl SettingsState {
    /// The rows of the section shown.
    pub(crate) fn rows(&self) -> Vec<Setting> {
        let mut sections = sections();
        let index = self.section.min(sections.len() - 1);
        sections.swap_remove(index).1
    }

    /// Show section `index`, from its top, with nothing being typed.
    pub(crate) fn show_section(&mut self, index: usize) {
        self.section = index.min(sections().len() - 1);
        self.focus = None;
        self.first_row = 0;
        self.typing = None;
    }

    /// Move the keyboard's row by `by`, stopping at both ends, and
    /// scroll so that it is one of the `fits` rows on screen.
    pub(crate) fn step(&mut self, by: i32, fits: usize) {
        let last = self.rows().len().saturating_sub(1);
        let next = match self.focus {
            None if by >= 0 => 0,
            None => last,
            Some(row) => moved(row, by, last),
        };
        self.focus = Some(next);
        self.keep_in_view(next, fits);
    }

    /// Scroll by `by` rows, stopping at both ends.
    pub(crate) fn scroll(&mut self, by: i32, fits: usize) {
        let most = self.rows().len().saturating_sub(fits.max(1));
        self.first_row = moved(self.first_row, by, most);
    }

    /// Backspace in the text being typed: all of it goes if all of
    /// it is selected, else its last character.
    pub(crate) fn rub_out(&mut self) {
        let Some((_, text)) = &mut self.typing else {
            return;
        };
        if std::mem::take(&mut self.all_selected) {
            text.clear();
        } else {
            text.pop();
        }
    }

    /// Type `typed` into the row being edited, up to `most`
    /// characters in all. Control characters, and characters the row
    /// does not take (a letter in a number), are left out. The first
    /// character taken replaces text that is all selected.
    pub(crate) fn type_text(&mut self, typed: &str, most: usize) {
        let Some((setting, text)) = &mut self.typing else {
            return;
        };
        for c in typed.chars().filter(|c| !c.is_control()) {
            let so_far = if self.all_selected { "" } else { text.as_str() };
            if so_far.chars().count() >= most || !setting.takes(so_far, c) {
                continue;
            }
            if std::mem::take(&mut self.all_selected) {
                text.clear();
            }
            text.push(c);
        }
    }

    fn keep_in_view(&mut self, row: usize, fits: usize) {
        let fits = fits.max(1);
        if row < self.first_row {
            self.first_row = row;
        } else if row >= self.first_row + fits {
            self.first_row = row + 1 - fits;
        }
    }

    /// The page to draw for `config` and the theme in use.
    pub(crate) fn view(
        &self,
        config: &FluxConfig,
        theme: &str,
        colors: &ResolvedTheme,
        file: &str,
    ) -> PageView {
        let all = sections();
        let section = self.section.min(all.len().saturating_sub(1));
        // With no sections there is nothing to show: an empty page.
        let (heading, rows): (&str, &[Setting]) = all
            .get(section)
            .map_or(("", &[]), |(heading, rows)| (*heading, rows.as_slice()));
        PageView {
            sections: all.iter().map(|(name, _)| (*name).to_string()).collect(),
            section,
            heading: heading.to_string(),
            rows: rows
                .iter()
                .map(|setting| {
                    let typing =
                        self.typing
                            .as_ref()
                            .filter(|(row, _)| row == setting)
                            .map(|(_, text)| super::Typing {
                                text: text.as_str(),
                                selected: self.all_selected,
                            });
                    PageRow {
                        label: setting.label(),
                        detail: setting.detail().into(),
                        control: setting.control(config, theme, colors, typing),
                    }
                })
                .collect(),
            focus: self.focus,
            footer: file.to_string(),
            first_row: self.first_row,
        }
    }
}
