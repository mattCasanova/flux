//! The menu under the sidebar's plus: what is the plus's alone. A
//! press on the plus opens it, let down from the plus's foot, wherever
//! the plus is drawn; another press on the plus closes it (the plus is
//! its opener, `menu.rs`), and the plus is lit while it is open
//! (`sidebar.rs`). What it offers is `crate::palette::plus_menu`; the
//! rest is the general menu's.

use flux_types::num;

use super::super::App;
use super::MenuAnchor;

/// The foot of the sidebar's plus as drawn, in whole pixels: where its
/// menu hangs from. None when no plus is drawn.
pub(super) fn foot_of_plus(renderer: &flux_renderer::Renderer) -> Option<(u32, u32)> {
    let plus = renderer.sidebar_plus_rect()?;
    Some((
        num::u32_from_f32(plus.x),
        num::u32_from_f32(plus.y + plus.height),
    ))
}

impl App {
    /// Open the menu under the plus, which was just pressed. A plus
    /// that was not drawn cannot have been pressed: that is a bug,
    /// logged, and no menu opens.
    pub(in crate::app) fn open_plus_menu(&mut self) {
        if self.view.renderer.as_ref().and_then(foot_of_plus).is_none() {
            log::error!("the sidebar's plus was pressed, and no plus is drawn: no menu opens");
            return;
        }
        let Some(menu) = crate::palette::plus_menu() else {
            log::error!("the plus's menu has no rows: no menu opens");
            return;
        };
        self.open_menu(menu, MenuAnchor::Plus);
    }
}
