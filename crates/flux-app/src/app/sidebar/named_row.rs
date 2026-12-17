//! The row a name is typed in: the one place that turns what is being
//! named into its row of the sidebar, for the drawing and for the
//! rows kept, so that the two agree.

use flux_renderer::NameField;

use super::groups::{Plan, Shown};
use crate::app::App;
use crate::app::naming::{Named, Naming};

impl App {
    /// A group is being named: with one group and no name, it is given
    /// its row for the naming.
    pub(super) fn names_a_group(&self) -> bool {
        self.sidebar
            .naming
            .as_ref()
            .is_some_and(Naming::names_a_group)
    }

    /// The name being typed, in its row of `plan`: a tab's row for a
    /// tab, the group's own row for a group, never one of its tabs'.
    /// `None` with no naming, or none to be seen (see
    /// `drop_naming_out_of_sight`).
    pub(super) fn name_field(&self, plan: &Plan<'_>) -> Option<NameField> {
        let naming = self.sidebar.naming.as_ref()?;
        let named = self.named_now()?;
        let row = plan.rows.iter().position(|shown| match (shown, named) {
            (Shown::Tab { index, .. }, Named::Tab(at)) => *index == at,
            (Shown::Group(group), Named::Group(k)) => group.k == k,
            (Shown::Tab { .. }, Named::Group(_)) | (Shown::Group(_), Named::Tab(_)) => false,
        })?;
        Some(NameField {
            row,
            text: naming.text().to_owned(),
            caret: naming.caret(),
        })
    }
}

#[cfg(test)]
impl App {
    /// For tests: what each row is kept to stand for agrees with the
    /// rows last drawn and with the tabs and groups now.
    pub(in crate::app) fn rows_kept_are_rows_drawn(&self) -> bool {
        let drawn = self.sidebar.last_drawn.as_ref();
        let drawn = drawn.map(|(list, ..)| list.rows.len());
        drawn == Some(self.sidebar.row_of.len()) && self.rows_now() == self.sidebar.row_of
    }
}
