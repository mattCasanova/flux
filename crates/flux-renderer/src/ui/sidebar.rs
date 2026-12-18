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
//!
//! The rows and how the panel looks are values on the scene. This
//! draws them.

mod layout;
mod panel;
mod sweep;

use crate::renderer::Renderer;
use crate::ui::kit::{Screen, measure};
use flux_types::{Color, Rect, Scene, SidebarStrip, num};
use layout::Layout;
use panel::{Marks, Panel};

pub use flux_types::{
    GroupRow, NameField, SidebarEntry, SidebarList, SidebarLook, SidebarRow, Sweep, TabStatus,
};
pub(crate) use layout::SidebarPlaces;

/// What the panel was last drawn from. The same panel, on the same
/// screen, in a window of the same height, is not sent again.
pub(crate) struct Kept {
    panel: SidebarStrip,
    window_px: u32,
    screen: Screen,
}

/// The panel as last drawn, and how many times it has been sent.
#[derive(Default)]
pub(crate) struct Book {
    kept: Option<Kept>,
    sends: u64,
}

impl Book {
    /// The lists drawn from this panel are stale. The next draw
    /// sends them again.
    pub(crate) fn stale(&mut self) {
        self.kept = None;
    }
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

    /// Draw `list` as the scene's sidebar. No footer comes with it.
    ///
    /// The scene pictures and the pixel tests draw the panel this way.
    #[doc(hidden)]
    pub fn show_sidebar(
        &mut self,
        list: &SidebarList,
        focused: usize,
        hovered: Option<usize>,
        look: SidebarLook,
    ) {
        self.draw(&Scene {
            sidebar: Some(SidebarStrip {
                list: list.clone(),
                focused,
                hovered,
                look,
            }),
            ..Scene::default()
        });
    }

    /// Take the sidebar off the screen.
    pub fn hide_sidebar(&mut self) {
        self.sidebar_book.kept = None;
        self.sidebar_places = SidebarPlaces::none();
        if self.sidebar_instances.is_empty() {
            return;
        }
        self.sidebar_instances.clear();
        self.note_sidebar_sent();
        self.rebuild_combined_buffer();
    }

    /// Draw the panel `scene` holds. The same panel, on the same
    /// screen, in a window of the same height, is left as it is.
    pub(crate) fn paint_sidebar(&mut self, panel: &SidebarStrip) {
        let window_px = self.gpu.surface_config.height;
        let window_h = num::f32_from_u32(window_px);
        let screen = self.screen();
        let same = self.sidebar_book.kept.as_ref().is_some_and(|kept| {
            kept.panel == *panel && kept.window_px == window_px && kept.screen == screen
        });
        if same {
            return;
        }
        let SidebarStrip {
            list,
            focused,
            hovered,
            look,
        } = panel;
        let layout = Layout::new(*look, self.ui_scale, window_h);
        let ui = self.ui.clone();
        let outline = self.sidebar_box_outline;

        let mut instances = std::mem::take(&mut self.sidebar_instances);
        instances.clear();
        let places = if look.width > 0.0 && !list.rows.is_empty() {
            let mut canvas = self.canvas(&ui, &mut instances);
            Panel::new(layout, outline).draw(
                &mut canvas,
                list,
                Marks {
                    focused: *focused,
                    hovered: *hovered,
                },
            )
        } else {
            SidebarPlaces::none()
        };

        self.sidebar_instances = instances;
        self.sidebar_places = places;
        self.sidebar_book.kept = Some(Kept {
            panel: panel.clone(),
            window_px,
            screen,
        });
        self.note_sidebar_sent();
        self.rebuild_from_sidebar();
    }

    /// How many times the panel has sent its lists to the GPU again.
    /// For tests: a panel set as it was sends nothing.
    #[doc(hidden)]
    pub const fn sidebar_sent(&self) -> u64 {
        self.sidebar_book.sends
    }

    const fn note_sidebar_sent(&mut self) {
        self.sidebar_book.sends = self.sidebar_book.sends.wrapping_add(1);
    }
}
