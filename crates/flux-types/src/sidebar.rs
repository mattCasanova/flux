//! The sidebar's rows, as the app prepares them. The renderer draws
//! the panel and answers which row a point is over.

use std::ops::Range;

use crate::Icon;

/// What the sidebar shows: its rows, top to bottom, which of them
/// the open group's box holds, and a name being typed in one.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarList {
    /// Every row, top to bottom. `focused` and `hovered` on the
    /// scene's strip, and the rows a hit names, are indexes into it.
    pub rows: Vec<SidebarRow>,
    /// The rows inside the open group's box: the group's own row
    /// first, then its tabs. `None` for no box.
    pub open_box: Option<Range<usize>>,
    /// A name being typed, in place of a row's words. `None` for none.
    pub name_field: Option<NameField>,
}

/// A name being typed in a row, in place of its words, its key and
/// its close button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameField {
    /// The row it is in.
    pub row: usize,
    /// What has been typed.
    pub text: String,
    /// How many characters come before the text cursor.
    pub caret: usize,
}

impl SidebarList {
    /// A row for each of `entries`, no box and no name being typed.
    #[must_use]
    pub fn of_tabs(entries: Vec<SidebarEntry>) -> Self {
        Self {
            rows: entries.into_iter().map(SidebarRow::Tab).collect(),
            open_box: None,
            name_field: None,
        }
    }

    /// The name being typed, if it is in a row of the list.
    ///
    /// One in a row past the list is the app's mistake: it is logged,
    /// and nothing is returned.
    #[must_use]
    pub fn name_field_in_list(&self) -> Option<&NameField> {
        let field = self.name_field.as_ref()?;
        if field.row < self.rows.len() {
            return Some(field);
        }
        log::error!(
            "a name is being typed in row {} of a list of {}: no field is drawn",
            field.row,
            self.rows.len()
        );
        None
    }

    /// The rows the box holds, if it is one that can be drawn.
    ///
    /// The box must lie inside the list, start on a group's row and
    /// hold only tabs' rows after it. Any other is the app's mistake:
    /// it is logged, and nothing is returned.
    #[must_use]
    pub fn box_rows(&self) -> Option<Range<usize>> {
        let rows = self.open_box.clone()?;
        let whole = self.rows.get(rows.clone()).is_some_and(|held| {
            matches!(held, [SidebarRow::Group(_), tabs @ ..]
                if tabs.iter().all(|row| matches!(row, SidebarRow::Tab(_))))
        });
        if whole {
            return Some(rows);
        }
        log::error!(
            "the sidebar's box holds rows {rows:?} of {}: it must lie in the list, start on a group's row and hold only tabs' rows after it. Drawn with no box",
            self.rows.len()
        );
        None
    }
}

/// One row of the sidebar, prepared by the app.
#[derive(Debug, Clone, PartialEq)]
pub enum SidebarRow {
    /// A tab.
    Tab(SidebarEntry),
    /// A group of tabs: the open one heads its box, a closed one is
    /// all that is shown of it.
    Group(GroupRow),
}

/// A group's sidebar row, prepared by the app. It has no close button
/// and no bar. Whether it is the open group is said by the list's
/// box, which it heads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRow {
    /// Its name, or its number when it has none.
    pub name: String,
    /// How many tabs it holds.
    pub count: usize,
    /// The strongest mark among its tabs: the dot on its icon.
    pub mark: TabStatus,
    /// The key that brings it to the front ("⇧⌘2"), shown at the
    /// row's far end. Empty for none.
    pub hint: String,
}

/// One tab's sidebar row, prepared by the app.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarEntry {
    /// The entry's first line: the tab's label.
    pub title: String,
    /// Dim second line: "branch · folder" or the cwd.
    pub subtitle: String,
    /// What the dot on the icon says.
    pub status: TabStatus,
    /// What kind of tab it is.
    pub icon: Icon,
    /// The key that goes to it ("⌘1"), shown at the entry's far end.
    /// Empty for none.
    pub hint: String,
    /// The bar along its foot while it works, if it has one.
    pub sweep: Option<Sweep>,
}

/// The bar along the foot of a working entry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sweep {
    /// Work of unknown length: a piece that slides across and starts
    /// again. How far through one crossing it is, from 0 to 1.
    Sliding(f32),
    /// The program says how far along it is, from 0 to 1.
    Filled(f32),
}

/// How the panel is drawn this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidebarLook {
    /// The panel's width now, in pixels.
    pub width: f32,
    /// Where it starts: the bottom of the titlebar, in pixels.
    pub top: f32,
    /// How far the entries' words are shown: 1 in the full panel, 0
    /// in the rail, between the two while the rail opens or closes.
    pub labels: f32,
    /// The panel lies over the panes (the rail, opened): it casts a
    /// shadow on them.
    pub floating: bool,
    /// The plus is drawn lit: the pointer is on it, or its menu is
    /// open.
    pub plus_lit: bool,
}

/// The one thing worth knowing about a tab at a glance.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TabStatus {
    /// Nothing to report — no dot.
    #[default]
    Idle,
    /// A command is executing somewhere in this tab.
    Running,
    /// A program is running but has gone quiet and is reading keys:
    /// it is waiting for you. Drawn hollow.
    Waiting,
    /// A command finished here while the tab was in the background.
    Finished,
    /// It finished with a non-zero exit code.
    Failed,
    /// A program here rang the bell while the tab was in the background.
    Bell,
    /// A program here says it has stopped for the person: a
    /// permission, a question, a sign-in.
    NeedsYou,
}

#[cfg(test)]
mod tests {
    use super::{GroupRow, NameField, SidebarEntry, SidebarList, SidebarRow, TabStatus};
    use crate::Icon;

    fn entry() -> SidebarEntry {
        SidebarEntry {
            title: "flux".into(),
            subtitle: String::new(),
            status: TabStatus::Idle,
            icon: Icon::SquareTerminal,
            hint: String::new(),
            sweep: None,
        }
    }

    fn tab() -> SidebarRow {
        SidebarRow::Tab(entry())
    }

    fn group() -> SidebarRow {
        SidebarRow::Group(GroupRow {
            name: "flux".into(),
            count: 2,
            mark: TabStatus::Idle,
            hint: String::new(),
        })
    }

    fn list(open_box: Option<std::ops::Range<usize>>) -> SidebarList {
        SidebarList {
            rows: vec![tab(), group(), tab(), tab(), group()],
            open_box,
            name_field: None,
        }
    }

    #[test]
    fn of_tabs_is_a_row_each_and_nothing_else() {
        let one = entry();
        let list = SidebarList::of_tabs(vec![one.clone()]);
        assert_eq!(list.rows, vec![SidebarRow::Tab(one)]);
        assert_eq!(list.open_box, None);
        assert_eq!(list.name_field, None);
        assert!(SidebarList::of_tabs(Vec::new()).rows.is_empty());
    }

    #[test]
    fn a_name_is_drawn_only_in_a_row_the_list_has() {
        let mut list = SidebarList::of_tabs(vec![entry()]);
        let (got, log) = flux_testlog::logged(|| list.name_field_in_list().is_some());
        assert!(!got, "no name is being typed");
        assert!(log.is_empty(), "no name is not a mistake");

        list.name_field = Some(NameField {
            row: 0,
            text: "api".into(),
            caret: 2,
        });
        assert_eq!(
            list.name_field_in_list().map(|field| field.text.as_str()),
            Some("api")
        );

        list.name_field = Some(NameField {
            row: 1,
            text: "no".into(),
            caret: 0,
        });
        let (got, log) = flux_testlog::logged(|| list.name_field_in_list().is_some());
        assert!(!got, "the row is past the list");
        assert!(!log.is_empty(), "a row past the list is logged");
    }

    #[test]
    fn a_box_is_drawn_only_from_a_groups_row_within_the_list() {
        let (rows, log) = flux_testlog::logged(|| list(Some(1..4)).box_rows());
        assert_eq!(rows, Some(1..4));
        assert!(log.is_empty(), "a box that can be drawn is not a mistake");
        assert_eq!(list(Some(1..2)).box_rows(), Some(1..2));
        assert_eq!(list(None).box_rows(), None);
        assert_eq!(list(Some(4..5)).box_rows(), Some(4..5), "the last group");

        let (rows, log) = flux_testlog::logged(|| list(Some(0..4)).box_rows());
        assert_eq!(rows, None, "it starts on a tab's row");
        assert!(!log.is_empty(), "a box that cannot be drawn is logged");
        assert_eq!(list(Some(1..5)).box_rows(), None, "it holds a second group");
        assert_eq!(list(Some(4..6)).box_rows(), None, "it runs past the list");
        assert_eq!(list(Some(5..6)).box_rows(), None, "it starts past the list");
        assert_eq!(list(Some(1..1)).box_rows(), None, "it holds no row");
    }
}
