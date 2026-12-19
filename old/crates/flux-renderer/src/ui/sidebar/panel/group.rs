//! A group's row: the folder icon with the group's mark, then its
//! name, the number of tabs it holds and, at the far end, the key that
//! brings it to the front. When they crowd each other the count goes
//! first, then the key; the name is cut last.

use super::super::layout::Slot;
use super::super::{GroupRow, faded};
use super::{Panel, title_color};
use crate::atlas::{Icon, UiWeight};
use crate::ui::kit::{Canvas, measure};

/// What there is room for beside a group's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shown {
    count: bool,
    key: bool,
}

impl Panel {
    /// A group's row. `open` when it heads the box: its name is drawn
    /// heavier. It has no close button and no bar.
    pub(super) fn group(&self, canvas: &mut Canvas<'_>, group: &GroupRow, slot: Slot, open: bool) {
        let ui = canvas.ui;
        let bg = self.mark(canvas, slot);
        let mark = (Icon::Folder, group.mark);
        self.icon_and_dot(canvas, mark, slot, bg);
        if !self.layout.words() {
            return;
        }
        let weight = if open || slot.focused {
            UiWeight::Semibold
        } else {
            UiWeight::Regular
        };
        let (label, detail) = (canvas.pt(measure::LABEL_PT), canvas.pt(measure::DETAIL_PT));
        let (left, right) = (self.layout.text_left, self.layout.text_right);
        let room = (right - left).max(0.0);
        let gap = canvas.pt(measure::SIDEBAR_GROUP_GAP);
        let name = canvas.text(&group.name, label, weight, f32::INFINITY);
        let count = canvas.text(
            &group.count.to_string(),
            detail,
            UiWeight::Regular,
            f32::INFINITY,
        );
        let key = canvas.text(&group.hint, detail, UiWeight::Regular, f32::INFINITY);
        let shown = shown(room, gap, [name.width, count.width, key.width]);
        let labels = self.layout.look.labels;
        let dim = faded(ui.input_dim, labels);
        if shown.key {
            canvas.draw(&key, right - key.width, slot.band.text_top(detail), dim);
        }
        if shown.count {
            let after = left + name.width + gap;
            canvas.draw(&count, after, slot.band.text_top(detail), dim);
        }
        let name = if shown.key {
            name
        } else {
            canvas.text(&group.name, label, weight, room)
        };
        let color = faded(title_color(ui, slot.focused), labels);
        canvas.draw(&name, left, slot.band.text_top(label), color);
    }
}

/// What goes beside a name `name` pixels wide, in `room`: the count
/// and the key if the name fits whole beside both, else the key if it
/// fits whole beside that, else neither, and the name is cut to the
/// room. `gap` keeps each apart from the one before; an empty one
/// (no width) takes no room.
fn shown(room: f32, gap: f32, [name, count, key]: [f32; 3]) -> Shown {
    let beside = |width: f32| if width > 0.0 { gap + width } else { 0.0 };
    if name + beside(count) + beside(key) <= room {
        return Shown {
            count: true,
            key: true,
        };
    }
    Shown {
        count: false,
        key: name + beside(key) <= room,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Shown = Shown {
        count: true,
        key: true,
    };
    const KEY: Shown = Shown {
        count: false,
        key: true,
    };
    const NAME: Shown = Shown {
        count: false,
        key: false,
    };

    #[test]
    fn the_count_goes_first_then_the_key_and_the_name_is_cut_last() {
        // A name 50 wide, a count 10 and a key 20, 5 apart: all three
        // take 90.
        let widths = [50.0, 10.0, 20.0];
        assert_eq!(shown(90.0, 5.0, widths), ALL);
        assert_eq!(shown(89.0, 5.0, widths), KEY, "the count goes");
        assert_eq!(shown(75.0, 5.0, widths), KEY);
        assert_eq!(shown(74.0, 5.0, widths), NAME, "then the key");
        assert_eq!(shown(50.0, 5.0, widths), NAME);
        assert_eq!(shown(10.0, 5.0, widths), NAME, "the name, cut");
    }

    #[test]
    fn a_row_with_no_key_keeps_its_count_while_it_fits() {
        let widths = [50.0, 10.0, 0.0];
        assert_eq!(shown(65.0, 5.0, widths), ALL);
        assert_eq!(
            shown(64.0, 5.0, widths),
            KEY,
            "no key is drawn: it is empty"
        );
    }
}
