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

mod layout;
mod panel;
mod sweep;

use crate::atlas::Icon;
use crate::renderer::Renderer;
use crate::ui::kit::measure;
use flux_types::{Color, Rect, num};
use layout::{Layout, Slot};
use panel::Panel;

pub(crate) use layout::SidebarPlaces;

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

/// What of the sidebar's rows, as last drawn, a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarHit {
    /// No row: above the first, below the last drawn, or no panel
    /// drawn at all.
    Nothing,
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

    /// What of the sidebar's rows, as last drawn, (`x`, `y`) is over.
    /// The rows are told apart by `y` alone, and the hit stops at the
    /// last row drawn. Whether the point is on the panel at all is the
    /// caller's to say: a rail on its way open takes the pointer past
    /// what is drawn of it.
    pub fn sidebar_hit(&self, x: f32, y: f32) -> SidebarHit {
        self.sidebar_places.hit(x, y)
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
    /// `hovered` is the entry under the pointer, if any: it gets a
    /// faint highlight and, in the full panel, a close button in
    /// place of its key (see [`Self::sidebar_hit`]).
    pub fn set_sidebar(
        &mut self,
        entries: &[SidebarEntry],
        focused: usize,
        hovered: Option<usize>,
        look: SidebarLook,
    ) {
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let layout = Layout::new(look, self.ui_scale, window_h);
        let ui = self.ui.clone();

        let mut instances = std::mem::take(&mut self.sidebar_instances);
        instances.clear();
        let mut places = SidebarPlaces::none();
        if look.width > 0.0 && !entries.is_empty() {
            places = SidebarPlaces::of(look.width);
            let mut canvas = self.canvas(&ui, &mut instances);
            let panel = Panel::new(layout);
            panel.background(&mut canvas);
            for (index, entry) in entries.iter().enumerate() {
                let Some(band) = layout.band(index) else {
                    break;
                };
                let slot = Slot {
                    index,
                    band,
                    focused: index == focused,
                    hovered: hovered == Some(index),
                };
                panel.entry(&mut canvas, entry, slot);
                places.add(slot, layout.close_button(slot));
            }
            panel.edge(&mut canvas);
        }

        self.sidebar_instances = instances;
        self.sidebar_places = places;
        self.rebuild_from_sidebar();
    }
}
