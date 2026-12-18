//! The changes column: every changed file as a card, its diff under
//! its header, in one scroll, drawn in a rect the app hands over.
//!
//! The app says what is on screen ([`ChangesView`]): only the rows
//! that fit, from the row it has scrolled to. Every row is one row of
//! the terminal's font high, so scrolling is a count of rows and
//! [`Renderer::changes_rows_that_fit`] says how many to hand over.
//! The colors of a diff come with the view ([`ChangesLook`]); the
//! rest is the chrome's. As it draws, the column notes where each
//! thing that can be pressed is, and [`Renderer::changes_hit`]
//! answers from that. One column is kept for each surface id, so two
//! can be on screen at once.

mod header;
mod hits;
mod layout;
mod paint;
mod rows;

use crate::renderer::Renderer;
use crate::ui::kit::has_room;
use flux_types::Rect;
use layout::Layout;
use paint::Painter;

use hits::{Asked, Drawn};

pub(crate) use hits::Columns;

pub use flux_types::{ChangeMark, ChangesHit, ChangesLook, ChangesView, ColumnRow, LineKind};

/// Says that the column of surface `id` was handed `rect`, which has
/// no room: a caller's mistake, which the column will not draw.
fn no_room(id: u64, rect: Rect) {
    log::error!(
        "the changes column of surface {id} was handed {rect:?}, which has no room: \
         nothing is drawn until it has room"
    );
}

impl Renderer {
    /// How many rows of the column fit in `rect`: no more are drawn.
    /// None in a rect with no room, which only
    /// [`Renderer::set_surface_changes`] logs.
    pub fn changes_rows_that_fit(&self, rect: Rect) -> usize {
        if !has_room(rect) {
            return 0;
        }
        self.changes_layout(rect).fits
    }

    /// What of the column of surface `id`, as last drawn, the point
    /// (`x`, `y`) is over.
    pub fn changes_hit(&self, id: u64, x: f32, y: f32) -> ChangesHit {
        match self.changes.get(id) {
            Some(drawn) => drawn.hit(x, y),
            None => ChangesHit::Outside,
        }
    }

    /// Draw `view` in `rect` as the column of surface `id`, or take
    /// that column down with `None`. Painted over the panes, under
    /// their frames. A rect with no width or height, or not a number,
    /// is a mistake: the column is taken down, and it is logged when
    /// the surface's rect comes to have no room, not again until it
    /// has had room. Set as it was last time, on a screen that has not
    /// changed, the column is left as it is and nothing is sent again.
    pub fn set_surface_changes(
        &mut self,
        id: u64,
        view: Option<&ChangesView>,
        rect: Rect,
        look: ChangesLook,
    ) {
        if view.is_some() && self.changes.lost_room(id, has_room(rect)) {
            no_room(id, rect);
        }
        let view = match view {
            Some(view) if has_room(rect) => view,
            _ => {
                if self.changes.remove(id).is_some() {
                    self.send_changes();
                }
                return;
            }
        };
        let screen = self.screen();
        let asked = Asked {
            view,
            rect,
            look,
            screen: &screen,
        };
        if self
            .changes
            .get(id)
            .is_some_and(|drawn| drawn.is_of(&asked))
        {
            return;
        }
        let layout = self.changes_layout(rect);
        let mut instances = match self.changes.remove(id) {
            Some(old) => old.instances,
            None => Vec::new(),
        };
        instances.clear();
        let mut hits = Vec::new();
        let mut canvas = self.canvas(&screen.ui, &mut instances);
        let fonts = (screen.style, screen.ground);
        Painter::new(&mut canvas, &layout, look, &mut hits, fonts).draw(view);
        let drawn = Drawn::new(instances, hits, rect, asked.owned());
        self.changes.insert(id, drawn);
        self.send_changes();
    }

    /// Where the parts of a column in `rect` go on this screen.
    fn changes_layout(&self, rect: Rect) -> Layout {
        let cell = (self.atlas.cell_width, self.atlas.cell_height);
        Layout::new(rect, self.ui_scale, cell)
    }

    /// Send the lists to the GPU again for a column that changed.
    fn send_changes(&mut self) {
        self.changes.count_sent();
        self.rebuild_combined_buffer();
    }

    /// How many times a column has sent the lists to the GPU again.
    /// For tests: a column set as it was sends nothing.
    #[doc(hidden)]
    pub const fn changes_sent(&self) -> u64 {
        self.changes.sent()
    }
}
