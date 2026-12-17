//! A row whose name is being typed: its highlight, icon and dot as
//! ever, and in place of its words, its key and its close button, the
//! field the name is typed in. No bar runs along it.

use super::super::layout::Slot;
use super::super::{NameField, SidebarRow};
use super::Panel;
use crate::atlas::Icon;
use crate::ui::kit::{Canvas, measure};
use flux_types::Rect;

impl Panel {
    /// `row`, in `slot`, with `field` in place of its words: from
    /// where they start to where they end, or wider, out over the
    /// panes, in a narrow panel; a control's height, in the middle of
    /// the row. Drawn once the words would be.
    pub(super) fn named(
        &self,
        canvas: &mut Canvas<'_>,
        row: &SidebarRow,
        slot: Slot,
        field: &NameField,
    ) {
        let bg = self.mark(canvas, slot);
        let mark = match row {
            SidebarRow::Tab(entry) => (entry.icon, entry.status),
            SidebarRow::Group(group) => (Icon::Folder, group.mark),
        };
        self.icon_and_dot(canvas, mark, slot, bg);
        if !self.layout.words() {
            return;
        }
        let left = self.layout.text_left;
        let width = (self.layout.text_right - left).max(canvas.px(measure::NAME_FIELD_LEAST));
        let height = canvas.px(measure::CONTROL_HEIGHT);
        let rect = Rect::new(left, slot.band.center(height), width, height);
        canvas.field_at(rect, &field.text, field.caret);
    }
}
