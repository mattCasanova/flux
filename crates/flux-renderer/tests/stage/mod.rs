//! The screens the scenes of `scenes.rs` are drawn on, and the camera
//! that takes their pictures.

mod camera;

pub(crate) use camera::Camera;
use flux_types::{Color, Rect, UiColors, num};

/// A screen to draw on: the window in pixels, the terminal font's
/// size in pixels, and how many pixels a point of the UI is.
#[derive(Clone, Copy)]
pub(crate) struct Stage {
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
    pub font: f32,
    pub ui: f32,
    /// Draw in a theme whose colors all differ: see [`distinct`].
    pub distinct: bool,
}

/// A plain screen and a 2x one, each also with the UI a quarter
/// larger (sizes that do not land on whole pixels by themselves),
/// and the plain screen again in colors that all differ.
pub(crate) const STAGES: [Stage; 5] = [
    Stage {
        name: "1x",
        width: 900,
        height: 640,
        font: 14.0,
        ui: 1.0,
        distinct: false,
    },
    Stage {
        name: "1x-ui1.25",
        width: 900,
        height: 640,
        font: 14.0,
        ui: 1.25,
        distinct: false,
    },
    Stage {
        name: "2x",
        width: 1800,
        height: 1280,
        font: 28.0,
        ui: 2.0,
        distinct: false,
    },
    Stage {
        name: "2x-ui2.5",
        width: 1800,
        height: 1280,
        font: 28.0,
        ui: 2.5,
        distinct: false,
    },
    Stage {
        name: "1x-distinct",
        width: 900,
        height: 640,
        font: 14.0,
        ui: 1.0,
        distinct: true,
    },
];

impl Stage {
    /// `points` of the window's layout in pixels on this screen.
    pub(crate) fn px(self, points: f32) -> f32 {
        points * self.font / 14.0
    }

    /// A window of `points` (width, height) of layout, in whole
    /// pixels on this screen: what a renderer is resized to.
    pub(crate) fn pixels(self, points: (f32, f32)) -> (u32, u32) {
        (
            num::u32_from_f32(self.px(points.0)),
            num::u32_from_f32(self.px(points.1)),
        )
    }

    pub(crate) const fn window(self) -> (f32, f32) {
        (
            num::f32_from_u32(self.width),
            num::f32_from_u32(self.height),
        )
    }

    /// The height of the titlebar, where the sidebar and panes start.
    pub(crate) fn top(self) -> f32 {
        self.px(34.0)
    }

    /// The room the panes share and the space it sits in (under the
    /// titlebar, the window's padding inside it), and the gap between
    /// two panes: 14 points, as the app lays panes out (`flux-mux`'s
    /// `SPLIT_GUTTER`), so twice the pixels on a 2x screen.
    pub(crate) fn pane_room(self) -> (Rect, Rect, f32) {
        let (width, height) = self.window();
        let pad = self.px(8.0);
        let room = Rect::new(
            pad,
            self.top() + pad,
            width - pad * 2.0,
            height - self.top() - pad * 2.0,
        );
        let outer = Rect::new(0.0, self.top(), width, height - self.top());
        (room, outer, self.px(14.0))
    }
}

/// The chrome's colors with every one different from every other.
/// In the default theme some are equal, and two of those swapped
/// would not show.
pub(crate) fn distinct(mut ui: UiColors) -> UiColors {
    let all = [
        &mut ui.accent,
        &mut ui.divider,
        &mut ui.cursor,
        &mut ui.cursor_text,
        &mut ui.selection,
        &mut ui.block_selected,
        &mut ui.search_match,
        &mut ui.search_focus,
        &mut ui.scrollbar_thumb,
        &mut ui.scrollbar_track,
        &mut ui.tab_bg,
        &mut ui.tab_text,
        &mut ui.tab_focused_bg,
        &mut ui.tab_focused_text,
        &mut ui.sidebar_running,
        &mut ui.sidebar_finished,
        &mut ui.sidebar_failed,
        &mut ui.sidebar_bell,
        &mut ui.sidebar_blocked,
        &mut ui.titlebar_bg,
        &mut ui.input_text,
        &mut ui.input_dim,
        &mut ui.popup_bg,
        &mut ui.popup_selected_bg,
        &mut ui.popup_selected_text,
        &mut ui.popup_directory,
        &mut ui.popup_file,
        &mut ui.popup_symlink,
        &mut ui.notice_bg,
        &mut ui.notice_text,
        &mut ui.sticky_bg,
        &mut ui.sticky_failed_bg,
        &mut ui.sticky_text,
        &mut ui.sticky_failed_text,
        &mut ui.pane_accent,
        &mut ui.input_rule,
        &mut ui.input_prompt,
        &mut ui.scrolled_bg,
    ];
    for (at, color) in all.into_iter().enumerate() {
        let n = num::f32_from_usize(at + 1);
        *color = Color::new(
            (n * 0.137 + 0.11).fract(),
            (n * 0.291 + 0.23).fract(),
            (n * 0.413 + 0.37).fract(),
            color.a,
        );
    }
    ui
}
