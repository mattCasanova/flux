//! Sidebar — the left tab panel. Each entry is an icon with a status
//! dot on its corner, then a title over a dim second line (branch ·
//! folder), then the key that goes to it. The focused entry gets a
//! rounded highlight and accent text. Over the entries, in a band of
//! its own, a plus button sits above the icons: the app hangs a menu
//! from it.
//!
//! The panel has two widths. Full shows all of that. As a rail it is
//! only as wide as the icons, and the same entries are drawn with
//! their words faded out: [`SidebarLook::labels`] says how far the
//! words are shown, so the rail can open over the panes smoothly.
//! Built from the kit: UI font, shapes, sizes in points.

mod layout;
mod panel;
mod sweep;

use crate::atlas::Icon;
use crate::renderer::Renderer;
use crate::ui::kit::measure;
use flux_types::{Color, Rect, num};
use layout::Layout;
use panel::{Marks, Panel};
use std::ops::Range;

pub(crate) use layout::SidebarPlaces;

/// What the sidebar shows: its rows, top to bottom, which of them
/// the open group's box holds, and a name being typed in one.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarList {
    /// Every row, top to bottom. `focused` and `hovered` in
    /// [`Renderer::set_sidebar`], and the rows [`SidebarHit`] names,
    /// are indexes into it.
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

    /// The name being typed, if it is in a row of the list; one in a
    /// row past the list is the app's mistake, logged, and drawn
    /// nowhere.
    fn name_field_in_list(&self) -> Option<&NameField> {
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

    /// The rows the box holds, if it is one that can be drawn: the
    /// one place that says which group is open. The box must lie
    /// inside the list, start on a group's row and hold only tabs'
    /// rows after it; any other is the app's mistake, logged, and
    /// drawn with no box.
    fn box_rows(&self) -> Option<Range<usize>> {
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

/// `color`, shown as far as `shown` (0 to 1) says.
fn faded(color: Color, shown: f32) -> Color {
    Color::new(color.r, color.g, color.b, color.a * shown.clamp(0.0, 1.0))
}

/// The open group's box's fill: the focused row's color, faint.
fn box_fill(ui: &flux_types::UiColors) -> Color {
    faded(ui.tab_focused_bg, measure::SIDEBAR_BOX_FILL)
}

/// The line round the open group's box, in the colors `ui`: worked
/// out once, when the colors are handed over. Its fill is
/// [`box_fill`]'s.
pub(crate) fn box_outline(ui: &flux_types::UiColors) -> Color {
    ui.sidebar_box_outline(measure::SIDEBAR_BOX_FILL)
}

/// The dot for a status: its color, and whether it is drawn hollow.
/// Filled = something is happening or happened; hollow = running,
/// but waiting on you; none = idle.
pub(crate) const fn status_mark(
    ui: &flux_types::UiColors,
    status: TabStatus,
) -> Option<(Color, bool)> {
    match status {
        TabStatus::Idle => None,
        TabStatus::Running => Some((ui.sidebar_running, false)),
        TabStatus::Waiting => Some((ui.sidebar_running, true)),
        TabStatus::Finished => Some((ui.sidebar_finished, false)),
        TabStatus::Failed => Some((ui.sidebar_failed, false)),
        TabStatus::Bell => Some((ui.sidebar_bell, false)),
        TabStatus::NeedsYou => Some((ui.sidebar_blocked, false)),
    }
}

/// What of the sidebar, as last drawn, a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarHit {
    /// No row: above the first, below the last drawn, beside the
    /// plus, or no panel drawn at all.
    Nothing,
    /// The plus button over the rows.
    Plus,
    /// The row with this index in those last drawn, off its close
    /// button.
    Row(usize),
    /// The close button of the row with this index: only the hovered
    /// row of a fully open panel shows one.
    Close(usize),
}

impl Renderer {
    /// The panel's width as a rail, in pixels: an icon and the space
    /// around it.
    pub fn sidebar_rail_width(&self) -> f32 {
        (self.px(measure::SIDEBAR_ENTRY_INSET) + self.px(measure::SIDEBAR_ENTRY_PAD)) * 2.0
            + self.px(measure::SIDEBAR_ICON)
    }

    /// What of the sidebar, as last drawn, (`x`, `y`) is over. The
    /// plus is hit inside its square; the rows are told apart by `y`
    /// alone, and the hit stops at the last row drawn. Whether the
    /// point is on the panel at all is the caller's to say: a rail on
    /// its way open takes the pointer past what is drawn of it.
    pub fn sidebar_hit(&self, x: f32, y: f32) -> SidebarHit {
        self.sidebar_places.hit(x, y)
    }

    /// Where the plus button was last drawn; `None` when it was not
    /// (no rows, no panel, or no room for it). The app hangs the
    /// plus's menu from it.
    pub const fn sidebar_plus_rect(&self) -> Option<Rect> {
        self.sidebar_places.plus()
    }

    /// Where row `row` was last drawn, across the panel's width;
    /// `None` for a row not drawn.
    pub fn sidebar_row_rect(&self, row: usize) -> Option<Rect> {
        self.sidebar_places.row_rect(row)
    }

    /// Take the sidebar off the screen.
    pub fn hide_sidebar(&mut self) {
        self.sidebar_places = SidebarPlaces::none();
        if self.sidebar_instances.is_empty() {
            return;
        }
        self.sidebar_instances.clear();
        self.rebuild_combined_buffer();
    }

    /// Rebuild the sidebar as `look` says. The panel spans from
    /// `look.top` to the window's bottom; a row that would end past
    /// the window's foot is not drawn, nor any after it.
    ///
    /// `focused` is the row in front, `hovered` the row under the
    /// pointer, if any: it gets a faint highlight and, if it is a
    /// tab's row in the full panel, a close button in place of its
    /// key (see [`Self::sidebar_hit`]).
    pub fn set_sidebar(
        &mut self,
        list: &SidebarList,
        focused: usize,
        hovered: Option<usize>,
        look: SidebarLook,
    ) {
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let layout = Layout::new(look, self.ui_scale, window_h);
        let ui = self.ui.clone();
        let outline = self.sidebar_box_outline;

        let mut instances = std::mem::take(&mut self.sidebar_instances);
        instances.clear();
        let places = if look.width > 0.0 && !list.rows.is_empty() {
            let mut canvas = self.canvas(&ui, &mut instances);
            Panel::new(layout, outline).draw(&mut canvas, list, Marks { focused, hovered })
        } else {
            SidebarPlaces::none()
        };

        self.sidebar_instances = instances;
        self.sidebar_places = places;
        self.rebuild_from_sidebar();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tab's row, a group's row, two tabs' rows and another group's
    /// row, with `open_box` for its box.
    fn list(open_box: Option<Range<usize>>) -> SidebarList {
        let tab = || {
            SidebarRow::Tab(SidebarEntry {
                title: "flux".into(),
                subtitle: String::new(),
                status: TabStatus::Idle,
                icon: Icon::SquareTerminal,
                hint: String::new(),
                sweep: None,
            })
        };
        let group = SidebarRow::Group(GroupRow {
            name: "flux".into(),
            count: 2,
            mark: TabStatus::Idle,
            hint: String::new(),
        });
        SidebarList {
            rows: vec![tab(), group.clone(), tab(), tab(), group],
            open_box,
            name_field: None,
        }
    }

    #[test]
    fn a_box_is_drawn_only_from_a_groups_row_within_the_list() {
        assert_eq!(list(Some(1..4)).box_rows(), Some(1..4));
        assert_eq!(list(Some(1..2)).box_rows(), Some(1..2));
        assert_eq!(list(None).box_rows(), None);
        assert_eq!(
            list(Some(0..4)).box_rows(),
            None,
            "it starts on a tab's row"
        );
        assert_eq!(list(Some(1..5)).box_rows(), None, "it holds a second group");
        assert_eq!(list(Some(4..5)).box_rows(), Some(4..5), "the last group");
        assert_eq!(list(Some(4..6)).box_rows(), None, "it runs past the list");
        assert_eq!(list(Some(5..6)).box_rows(), None, "it starts past the list");
        assert_eq!(list(Some(1..1)).box_rows(), None, "it holds no row");
    }
}
