//! A menu hung from a thing: its rows in sections, which row is lit,
//! and the panel that shows it. Pure, as the palette is: where it
//! hangs, its keys and its picks are `app/overlays/menu.rs`'s. Each
//! user gives only its rows (the plus's are in `plus_menu.rs`).

use flux_renderer::{OverlayPanel, OverlayRow, OverlaySection};
use flux_terminal::state::BlockRef;

use super::block_menu::BlockCommand;
use crate::keys::{Action, Keymap};

/// What a row does when it is picked. Data, never a closure: a user
/// of the menu adds a variant and the one place that runs commands
/// (`App::run_menu_command`) is asked by the compiler for its arm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MenuCommand {
    /// Run this action, as its chord would.
    Do(Action),
    /// Do this to that block: the block's menu (`block_menu.rs`).
    Block(BlockCommand, BlockRef),
}

/// The text on the right of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MenuHint {
    /// The chord of this action, written as the palette writes it
    /// ("—" for none) from the keymap in use when the panel is made.
    Chord(Action),
    /// This text.
    Text(String),
    /// Nothing.
    Blank,
}

/// One row: what it is, the text on its right, what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuRow {
    pub(crate) label: String,
    pub(crate) hint: MenuHint,
    pub(crate) command: MenuCommand,
}

impl MenuRow {
    /// A row that runs `action`: its label the action's, its hint the
    /// action's chord.
    pub(crate) fn action(action: Action) -> Self {
        Self {
            label: action.info().label.into(),
            hint: MenuHint::Chord(action),
            command: MenuCommand::Do(action),
        }
    }
}

/// A group of rows, under a heading if it has one. A heading is never
/// lit and never picked: it is not a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuSection {
    pub(crate) heading: Option<String>,
    pub(crate) rows: Vec<MenuRow>,
}

/// The rows and which of them is lit, the first when it opens. Rows
/// are counted across sections, as the renderer counts them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Menu {
    sections: Vec<MenuSection>,
    selected: usize,
}

impl Menu {
    /// A menu of `sections`, its first row lit. None when they hold no
    /// row: there is nothing to open.
    pub(crate) fn new(sections: Vec<MenuSection>) -> Option<Self> {
        let empty = sections.iter().all(|section| section.rows.is_empty());
        (!empty).then_some(Self {
            sections,
            selected: 0,
        })
    }

    /// Every row, top to bottom, across the sections.
    fn rows(&self) -> impl Iterator<Item = &MenuRow> {
        self.sections.iter().flat_map(|section| &section.rows)
    }

    /// The index of the last row.
    fn last(&self) -> usize {
        self.rows().count().saturating_sub(1)
    }

    /// Move the lit row, stopping at both ends.
    pub(crate) fn step(&mut self, by: i32) {
        self.selected = super::moved(self.selected, by, self.last());
    }

    /// The lit row.
    pub(crate) const fn selected(&self) -> usize {
        self.selected
    }

    /// Light row `row`, and say its command. A row the menu does not
    /// have is refused: it is a bug, logged; the lit row stays, and
    /// there is no command.
    pub(crate) fn select(&mut self, row: usize) -> Option<MenuCommand> {
        let Some(command) = self.rows().nth(row).map(|found| found.command.clone()) else {
            let selected = self.selected;
            log::error!("the menu has no row {row}: row {selected} stays lit");
            return None;
        };
        self.selected = row;
        Some(command)
    }

    /// The panel, let down from `at`, in pixels. A chord is written
    /// from `keymap` as it is now.
    pub(crate) fn panel(&self, keymap: &Keymap, at: (u32, u32)) -> OverlayPanel {
        let sections = self
            .sections
            .iter()
            .map(|section| OverlaySection {
                heading: section.heading.clone(),
                rows: section
                    .rows
                    .iter()
                    .map(|row| OverlayRow {
                        label: row.label.clone(),
                        hint: match &row.hint {
                            MenuHint::Chord(action) => super::hint(keymap, *action),
                            MenuHint::Text(text) => text.clone(),
                            MenuHint::Blank => String::new(),
                        },
                    })
                    .collect(),
            })
            .collect();
        OverlayPanel {
            title: String::new(),
            query: None,
            sections,
            selected: Some(self.selected),
            columns: 1,
            footer: String::new(),
            min_column_cells: 0,
            clear_backdrop: true,
            menu_at: Some(at),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(heading: Option<&str>, actions: &[Action]) -> MenuSection {
        MenuSection {
            heading: heading.map(str::to_string),
            rows: actions.iter().copied().map(MenuRow::action).collect(),
        }
    }

    /// Two rows, then a heading over a third: the plus's two and one
    /// more, so a step can cross the heading.
    fn headed() -> Menu {
        Menu::new(vec![
            section(None, &[Action::NewTab, Action::NewGroup]),
            section(Some("More"), &[Action::SplitRight]),
        ])
        .unwrap()
    }

    #[test]
    fn a_menu_of_no_rows_is_not_made() {
        assert_eq!(Menu::new(Vec::new()), None);
        assert_eq!(Menu::new(vec![section(Some("Empty"), &[])]), None);
    }

    #[test]
    fn the_selection_stops_at_both_ends() {
        let mut menu = headed();
        menu.step(-1);
        assert_eq!(menu.selected(), 0);
        menu.step(1);
        assert_eq!(menu.selected(), 1);
        menu.step(5);
        assert_eq!(menu.selected(), 2);
        menu.step(1);
        assert_eq!(menu.selected(), 2);
        menu.step(-5);
        assert_eq!(menu.selected(), 0);
    }

    /// Down from the last row of the first section lands on the first
    /// row under the heading, and the panel lights that row, counted
    /// as the renderer counts (headings are not rows). Fails on a
    /// menu that counts its heading as a row.
    #[test]
    fn a_step_goes_over_a_heading_to_the_row_under_it() {
        let mut menu = headed();
        menu.step(1);
        menu.step(1);
        assert_eq!(menu.selected(), 2);
        let panel = menu.panel(&Keymap::defaults(), (0, 0));
        assert_eq!(panel.selected, Some(2));
        assert_eq!(panel.sections[1].heading.as_deref(), Some("More"));
        assert_eq!(panel.sections[1].rows[0].label, "Split right");
        assert_eq!(menu.select(2), Some(MenuCommand::Do(Action::SplitRight)));
    }

    /// A row the menu has is lit and says its command. One it does not
    /// have is refused, with an error logged: the lit row stays. Fails
    /// on a select that clamps to the last row.
    #[test]
    fn a_row_it_does_not_have_is_refused_and_the_selection_stays() {
        let mut menu = headed();
        assert_eq!(menu.select(1), Some(MenuCommand::Do(Action::NewGroup)));
        assert_eq!(menu.select(0), Some(MenuCommand::Do(Action::NewTab)));
        let (picked, log) = flux_testlog::logged(|| menu.select(3));
        assert_eq!(picked, None);
        assert_eq!(menu.selected(), 0, "the selection stays");
        let errors = flux_testlog::at(&log, log::Level::Error);
        assert_eq!(errors, ["the menu has no row 3: row 0 stays lit"]);
    }

    /// The panel is a menu's: let down from the point given, one
    /// column, no title, no query, the window behind it undimmed.
    #[test]
    fn the_panel_hangs_from_the_point_as_a_menu() {
        let panel = headed().panel(&Keymap::defaults(), (10, 20));
        assert_eq!(panel.menu_at, Some((10, 20)));
        assert_eq!(panel.selected, Some(0));
        assert_eq!(panel.columns, 1);
        assert!(panel.clear_backdrop);
        assert!(panel.title.is_empty() && panel.query.is_none() && panel.footer.is_empty());
    }
}
