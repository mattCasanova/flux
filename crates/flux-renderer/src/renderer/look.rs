//! How things look from now on: the cursor, the chrome's colors, the
//! padding's color, the screen's scale and the UI font.

use crate::atlas;
use crate::renderer::{AltBgPolicy, CursorStyle, Renderer};
use flux_types::Color;

impl Renderer {
    /// How to draw the text cursor from now on, and whether it shows.
    /// Takes effect when the panes and input bars are next drawn.
    pub const fn set_cursor(&mut self, style: CursorStyle, on: bool) {
        self.cursor_style = style;
        self.cursor_on = on;
    }

    /// The cursor's box in a cell at (`x`, `y`): the whole cell for a
    /// block, a bar along its foot for an underline.
    pub(crate) fn cursor_rect(&self, x: f32, y: f32) -> ([f32; 2], [f32; 2]) {
        let (cell_w, cell_h) = (self.atlas.cell_width, self.atlas.cell_height);
        match self.cursor_style {
            CursorStyle::Block => ([x, y], [cell_w, cell_h]),
            CursorStyle::Underline => {
                let thick = (cell_h * 0.12).round().max(2.0);
                ([x, y + cell_h - thick], [cell_w, thick])
            }
        }
    }

    /// Use these chrome colors from now on.
    pub fn set_ui_theme(&mut self, ui: flux_types::UiColors) {
        self.sidebar_box_outline = crate::ui::sidebar::box_outline(&ui);
        self.ui = ui;
    }

    /// Set the window's background: the color the frame is cleared to,
    /// which shows in the padding. Forgets any padding color taken from
    /// a full-screen program.
    pub const fn set_clear_color(&mut self, color: Color) {
        self.clear_color = color;
        self.effective_clear_color = color;
        // A padding color settled on under a full-screen program was
        // settled on for the old colors: start over, or the window's
        // edge keeps the old theme's background until the program
        // next prints.
        self.alt_bg = crate::output::PaddingVote::new();
    }

    /// Set how the padding is colored while a full-screen program has
    /// the grid.
    pub fn set_alt_bg_policy(&mut self, policy: AltBgPolicy) {
        if policy != self.alt_bg_policy {
            // Whatever the old rule had settled on no longer holds.
            self.alt_bg = crate::output::PaddingVote::new();
        }
        self.alt_bg_policy = policy;
    }

    /// The rule in force for the padding under a full-screen program.
    pub const fn alt_bg_policy(&self) -> AltBgPolicy {
        self.alt_bg_policy
    }

    /// Tell the renderer how many pixels a point is on this screen.
    /// The caller redraws whatever is on screen afterwards.
    ///
    /// A `scale` that is not a positive, finite number is refused:
    /// an error in the log, and the scale stays what it was.
    pub fn set_ui_scale(&mut self, scale: f32) {
        if !(scale.is_finite() && scale > 0.0) {
            log::error!(
                "the screen scale must be a positive number, got {scale}: kept {}",
                self.ui_scale
            );
            return;
        }
        self.ui_scale = scale;
    }

    /// Set the font of the UI: `family` by name, or the system's own
    /// for an empty name. False, and nothing changed, if no font of
    /// that name is installed.
    pub fn set_ui_family(&mut self, family: &str) -> bool {
        let family = family.trim();
        if family.is_empty() {
            self.atlas.ui_family = atlas::system_ui_family(&self.atlas.font_system);
            return true;
        }
        // The name as the font itself spells it.
        let found = self.atlas.font_system.db().faces().find_map(|face| {
            face.families
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(family))
                .map(|(name, _)| name.clone())
        });
        match found {
            Some(name) => {
                self.atlas.ui_family = Some(name);
                true
            }
            None => false,
        }
    }

    /// `points` in pixels on this screen.
    pub(crate) fn pt(&self, points: f32) -> f32 {
        points * self.ui_scale
    }

    /// `points` in whole pixels on this screen.
    pub(crate) fn px(&self, points: f32) -> f32 {
        crate::ui::kit::measure::px(points, self.ui_scale)
    }

    /// Set the padding tint shown while the view is scrolled up into
    /// history. `None` keeps the plain background.
    pub const fn set_scrolled_background(&mut self, color: Option<Color>) {
        self.scrolled_bg = color;
    }
}
