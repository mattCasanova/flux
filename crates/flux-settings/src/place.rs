use crate::constants::SECTIONS;
use crate::setting::Setting;

// Where a person is on the settings page: the section shown, the row the
// keys are on, and how far it is scrolled. `fits` is how many rows the
// page has room for, which the view says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    section: usize,
    focus: Option<usize>,
    first_row: usize,
}

impl Place {
    #[must_use]
    pub const fn section(&self) -> usize {
        self.section
    }

    #[must_use]
    pub const fn focus(&self) -> Option<usize> {
        self.focus
    }

    #[must_use]
    pub const fn first_row(&self) -> usize {
        self.first_row
    }

    // The rows of the section shown.
    #[must_use]
    pub fn rows(&self) -> &'static [Setting] {
        SECTIONS
            .get(self.section)
            .map_or(&[], |section| section.rows)
    }

    #[must_use]
    pub fn setting_in_focus(&self) -> Option<Setting> {
        self.rows().get(self.focus?).copied()
    }

    // From its top, with no row in focus.
    pub fn show_section(&mut self, index: usize) {
        *self = Self {
            section: index.min(SECTIONS.len().saturating_sub(1)),
            focus: None,
            first_row: 0,
        };
    }

    // The section after the one shown, and round to the first.
    pub fn next_section(&mut self) {
        self.show_section((self.section + 1) % SECTIONS.len());
    }

    pub fn previous_section(&mut self) {
        self.show_section((self.section + SECTIONS.len() - 1) % SECTIONS.len());
    }

    // The row in focus moves down by `by` and stops at the last, and the
    // page scrolls to keep it on screen. With none in focus it is the
    // first.
    pub fn focus_down(&mut self, by: usize, fits: usize) {
        let next = self
            .focus
            .map_or(0, |row| row.saturating_add(by).min(self.last()));
        self.focus_on(next, fits);
    }

    // With none in focus it is the last.
    pub fn focus_up(&mut self, by: usize, fits: usize) {
        let next = self
            .focus
            .map_or_else(|| self.last(), |row| row.saturating_sub(by));
        self.focus_on(next, fits);
    }

    // The keys go to a row that was pressed, which is in view where it is.
    pub fn focus_on_row(&mut self, row: usize) {
        self.focus = Some(row.min(self.last()));
    }

    pub fn scroll_down(&mut self, by: usize, fits: usize) {
        let most = self.rows().len().saturating_sub(fits.max(1));
        self.first_row = self.first_row.saturating_add(by).min(most);
    }

    pub const fn scroll_up(&mut self, by: usize) {
        self.first_row = self.first_row.saturating_sub(by);
    }

    fn last(&self) -> usize {
        self.rows().len().saturating_sub(1)
    }

    fn focus_on(&mut self, row: usize, fits: usize) {
        self.focus = Some(row);
        // No lower than leaves the row the last on screen, and no higher
        // than the row itself.
        let lowest = (row + 1).saturating_sub(fits.max(1));
        self.first_row = self.first_row.clamp(lowest, row);
    }
}
