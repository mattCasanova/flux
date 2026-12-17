//! The window's least width: the panes beside the sidebar keep room
//! for a line of some length. Dragged narrower, a shell's lines fold
//! to a letter a row; its prompt, drawn again that narrow, wipes the
//! rows above it, and the blocks there are lost.

use flux_types::num;
use winit::dpi::PhysicalSize;

use super::super::App;
use super::padding_x;

/// The fewest columns of cells the panes keep beside the sidebar.
pub(crate) const LEAST_COLUMNS: f32 = 20.0;

impl App {
    /// The window's least width in pixels: the sidebar, the padding
    /// on each side of the panes, and [`LEAST_COLUMNS`] cells. `None`
    /// with no renderer to measure a cell.
    pub(crate) fn least_window_width(&self) -> Option<u32> {
        let cell_w = self.view.renderer.as_ref()?.cell_metrics().width;
        let pad_x = padding_x(&self.prefs.config, self.view.screen.scale);
        let width = self.sidebar_width_px() + pad_x * 2.0 + cell_w * LEAST_COLUMNS;
        Some(num::u32_from_f32(width.ceil()))
    }

    /// Give the window its least width, when it changed (the sidebar,
    /// the font or the scale did): a window narrower grows to it.
    pub(super) fn hold_least_window_width(&mut self) {
        let Some(width) = self.least_window_width() else {
            return;
        };
        if self.view.least_width == Some(width) {
            return;
        }
        self.view.least_width = Some(width);
        if let Some(window) = &self.view.window {
            window.set_min_inner_size(Some(PhysicalSize::new(width, 1)));
        }
    }
}
