//! Sidebar — the left tab panel. Each entry is an icon with a status
//! dot on its corner, then a title over a dim second line (branch ·
//! folder), then the key that goes to it. The focused entry gets a
//! rounded highlight and accent text.
//!
//! The panel has two widths. Full shows all of that. As a rail it is
//! only as wide as the icons, and the same entries are drawn with
//! their words faded out: [`SidebarLook::labels`] says how far the
//! words are shown, so the rail can open over the panes smoothly.
//! Built from the kit: UI font, shapes, sizes in points.

mod panel;
mod sweep;

use crate::atlas::Icon;
use crate::renderer::Renderer;
use crate::ui::kit::{Band, measure};
use flux_types::{Color, Rect, num};
use panel::{Panel, Slot};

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

/// Where entry `index`'s close button sits: a square in the middle
/// of the entry's height, just inside the right end of its highlight. One
/// function decides it for drawing and for click hit-testing, so
/// they cannot disagree. `scale` is pixels per point.
///
/// A panel too narrow to hold the button beside the status dot has
/// none: the rect is empty, so nothing is drawn and nothing is hit.
fn close_rect(index: usize, width: f32, top: f32, scale: f32) -> Rect {
    let entry_top = top
        + measure::px(measure::SIDEBAR_TOP_PAD, scale)
        + num::f32_from_usize(index) * measure::px(measure::SIDEBAR_ENTRY, scale);
    let x = width
        - measure::px(measure::SIDEBAR_ENTRY_INSET, scale)
        - measure::px(measure::SIDEBAR_ENTRY_PAD, scale) * 0.5
        - measure::px(measure::CLOSE_BUTTON, scale);
    let text_left = text_left(scale);
    let size = if x < text_left {
        0.0
    } else {
        measure::px(measure::CLOSE_BUTTON, scale)
    };
    Rect::new(
        x.max(0.0),
        entry_top + ((measure::px(measure::SIDEBAR_ENTRY, scale) - size) * 0.5).round(),
        size,
        size,
    )
}

/// Where an entry's words start, in pixels from the panel's left
/// edge: past the icon.
fn text_left(scale: f32) -> f32 {
    measure::px(measure::SIDEBAR_ENTRY_INSET, scale)
        + measure::px(measure::SIDEBAR_ENTRY_PAD, scale)
        + measure::px(measure::SIDEBAR_ICON, scale)
        + measure::px(measure::SIDEBAR_ICON_GAP, scale)
}

/// `color`, shown as far as `shown` (0 to 1) says.
fn faded(color: Color, shown: f32) -> Color {
    Color::new(color.r, color.g, color.b, color.a * shown.clamp(0.0, 1.0))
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

/// A panel `labels` open (0 is the rail, 1 the full panel) shows the
/// close button on its hovered entry: only when fully open. The app
/// asks the same question before it takes a click for the button.
#[must_use]
pub fn sidebar_shows_close(labels: f32) -> bool {
    labels > 0.99
}

impl Renderer {
    /// The panel's width as a rail, in pixels: an icon and the space
    /// around it.
    pub fn sidebar_rail_width(&self) -> f32 {
        (self.px(measure::SIDEBAR_ENTRY_INSET) + self.px(measure::SIDEBAR_ENTRY_PAD)) * 2.0
            + self.px(measure::SIDEBAR_ICON)
    }

    /// The clickable rect of entry `index`'s close button, for a panel
    /// `width` wide starting at `top`. Shown only on the hovered entry.
    pub fn sidebar_close_rect(&self, index: usize, width: f32, top: f32) -> Rect {
        close_rect(index, width, top, self.ui_scale)
    }

    /// Height of one sidebar entry in pixels.
    pub fn sidebar_entry_height(&self) -> f32 {
        self.px(measure::SIDEBAR_ENTRY)
    }

    /// Pixels between the titlebar and the first entry.
    pub fn sidebar_top_pad(&self) -> f32 {
        self.px(measure::SIDEBAR_TOP_PAD)
    }

    /// Take the sidebar off the screen.
    pub fn hide_sidebar(&mut self) {
        if self.sidebar_instances.is_empty() {
            return;
        }
        self.sidebar_instances.clear();
        self.rebuild_combined_buffer();
    }

    /// Rebuild the sidebar as `look` says. The panel spans from
    /// `look.top` to the window's bottom.
    ///
    /// `hovered` is the entry under the pointer, if any: it gets a
    /// faint highlight and, in the full panel, a close button in
    /// place of its key (see `sidebar_close_rect`).
    pub fn set_sidebar(
        &mut self,
        entries: &[SidebarEntry],
        focused: usize,
        hovered: Option<usize>,
        look: SidebarLook,
    ) {
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let scale = self.ui_scale;
        let ui = self.ui.clone();

        let mut instances = std::mem::take(&mut self.sidebar_instances);
        instances.clear();
        if look.width > 0.0 && !entries.is_empty() {
            let mut canvas = self.canvas(&ui, &mut instances);
            let panel = Panel::new(&canvas, look, scale, window_h);
            panel.background(&mut canvas);
            for (index, entry) in entries.iter().enumerate() {
                let top = panel.first_top + num::f32_from_usize(index) * panel.entry_h;
                if top + panel.entry_h > window_h {
                    break;
                }
                let slot = Slot {
                    index,
                    band: Band::new(top, panel.entry_h),
                    focused: index == focused,
                    hovered: hovered == Some(index),
                };
                panel.entry(&mut canvas, entry, slot);
            }
            panel.edge(&mut canvas);
        }

        self.sidebar_instances = instances;
        self.rebuild_from_sidebar();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the layout is sums and whole multiples of these sizes, which are exact; a pixel off by any amount is the bug"
    )]
    fn close_button_sits_inside_the_right_end_of_its_entry() {
        // A 480px panel below a 68px titlebar, on a 2x screen.
        let first = close_rect(0, 480.0, 68.0, 2.0);
        assert_eq!(first.width, 36.0);
        assert_eq!(first.height, 36.0);
        // Inside the highlight, which ends 12px from the panel's edge.
        assert!(first.x + first.width < 480.0 - 12.0);
        assert!(first.x + first.width > 480.0 - 40.0);
        // In the middle of the entry's height.
        assert_eq!(first.y + first.height * 0.5, 68.0 + 12.0 + 46.0);

        let third = close_rect(2, 480.0, 68.0, 2.0);
        assert_eq!(third.y, first.y + 2.0 * 92.0);
        assert_eq!(third.x, first.x);
    }

    #[test]
    fn close_button_is_half_the_size_on_a_plain_screen() {
        let button = close_rect(0, 240.0, 34.0, 1.0);
        assert_eq!((button.width, button.height), (18.0, 18.0));
    }

    #[test]
    fn a_very_narrow_panel_has_no_close_button() {
        let button = close_rect(0, 20.0, 0.0, 2.0);
        assert_eq!((button.width, button.height), (0.0, 0.0));
        assert!(button.x >= 0.0);
        // Just wide enough for the dot's slot and the button.
        assert!(close_rect(0, 160.0, 0.0, 2.0).width > 0.0);
    }
}
