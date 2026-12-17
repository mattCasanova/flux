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
use flux_types::{Color, Rect};
use layout::Layout;
use paint::Painter;

use hits::{Asked, Drawn, Screen};

pub(crate) use hits::Columns;

/// What the column shows, made by the app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangesView {
    /// The line at the top ("4 files · +6 −3").
    pub title: String,
    /// What the app has to say of the whole column: not a
    /// repository, git missing, a filter Flux did not run. Shown
    /// under the title; with no rows, in the middle of the column.
    pub note: Option<String>,
    /// The rows on screen, top to bottom, from `scroll_row`: no more
    /// than [`Renderer::changes_rows_that_fit`]. Rows past those are
    /// not drawn.
    pub rows: Vec<ColumnRow>,
    /// How many rows the whole column has, on screen or not.
    pub content_rows: usize,
    /// How many rows are scrolled off the top. With `content_rows`,
    /// where the scrollbar's thumb is.
    pub scroll_row: usize,
    /// How many digits each column of line numbers is wide: the most
    /// any line of the whole diff needs, rows off screen too, so the
    /// text does not move as the column scrolls. No fewer than three
    /// are shown. A number with more is cut from its left after a
    /// `…`; the columns are never widened for it.
    pub digits: usize,
}

/// One row of the column. `card` is the app's number for a file's
/// card: a hit on the card's row hands it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnRow {
    /// A blank row, between two cards.
    Gap,
    /// The name of a group of cards ("Not staged") and how many it
    /// holds.
    Group {
        /// The group's name.
        name: String,
        /// How many cards are in it.
        count: usize,
    },
    /// A card's header: the file, what happened to it, and its counts.
    Header {
        /// The card.
        card: usize,
        /// The file's path. Cut from its start when it does not fit,
        /// so the file's name stays.
        path: String,
        /// What happened to the file.
        mark: ChangeMark,
        /// Lines added and removed. Not shown when both are 0.
        added: usize,
        /// Lines removed.
        removed: usize,
        /// Its diff is folded away: the chevron points right.
        collapsed: bool,
        /// The card the keys act on. It shows its Open and copy-path
        /// buttons, as the card under the pointer does.
        selected: bool,
        /// A word on the card's diff: "reading…", "binary", "too
        /// large", an error. Shown dim after the path, in the room
        /// the path and the rest of the header leave.
        note: Option<String>,
    },
    /// A hunk's first line (`@@ -1,4 +1,5 @@ fn main`).
    Hunk {
        /// The card.
        card: usize,
        /// The line as the app words it.
        text: String,
    },
    /// A line of the diff, with its numbers in the old and the new
    /// file.
    Line {
        /// The card.
        card: usize,
        /// Its place among the card's rows, as the app counts them: a
        /// hit on the line hands it back.
        row: usize,
        /// Which file it is in.
        kind: LineKind,
        /// Its number in the old file, if it is there.
        old: Option<usize>,
        /// Its number in the new file, if it is there.
        new: Option<usize>,
        /// The line, its tabs already spaces. Cut at the column's edge.
        text: String,
        /// The file ends after it with no newline: a mark says so.
        no_newline: bool,
    },
    /// A stretch of lines that did not change, between two hunks.
    Fold {
        /// The card.
        card: usize,
        /// How many lines the stretch holds.
        hidden: usize,
    },
    /// The last row of a card whose diff was too long to keep whole.
    More {
        /// The card.
        card: usize,
        /// How many lines were left out.
        left_out: usize,
    },
}

/// What happened to a file, as the letter git gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeMark {
    /// Its lines changed (`M`).
    Modified,
    /// It is new (`A`).
    Added,
    /// It is gone (`D`).
    Deleted,
    /// It has a new path (`R`).
    Renamed,
    /// It is a copy of another file (`C`).
    Copied,
    /// A file became a link, or a link a file (`T`).
    TypeChanged,
    /// git does not track it (`?`).
    Untracked,
    /// A merge left it in conflict (`U`).
    Conflicted,
}

/// Which file a line of a diff is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Both: a line around the change.
    Context,
    /// The new only: on the added color's band.
    Added,
    /// The old only: on the removed color's band.
    Removed,
}

/// What of a column a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesHit {
    /// Not the column: outside its rect, or no column drawn.
    Outside,
    /// The column, but nothing on it that can be pressed.
    Column,
    /// A card's header, off its chevron and buttons.
    Header(usize),
    /// A card's chevron, which folds its diff away or back.
    Chevron(usize),
    /// A card's Open button.
    Open(usize),
    /// A card's copy-path button.
    CopyPath(usize),
    /// A line of a card's diff: the card, and the line's `row`.
    Line(usize, usize),
    /// A hunk's first line in a card.
    Hunk(usize),
    /// A stretch of a card's diff that did not change.
    Fold(usize),
    /// The row that says how many lines a card leaves out.
    More(usize),
}

/// The colors of a column's diff, resolved by the app from the theme,
/// and what the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChangesLook {
    /// The `+` of an added line, the added count, the mark of a new file.
    pub added: Color,
    /// The band behind an added line.
    pub added_band: Color,
    /// The `−` of a removed line, the removed count, the mark of a file gone.
    pub removed: Color,
    /// The band behind a removed line.
    pub removed_band: Color,
    /// The mark of a file changed in place, renamed or copied.
    pub changed: Color,
    /// A hunk's first line.
    pub hunk: Color,
    /// What the pointer is over, as [`Renderer::changes_hit`] last
    /// said. Its card, if it is on one, shows its buttons, and a
    /// button or a chevron under it is lit.
    pub hover: ChangesHit,
}

/// Whether a column can be drawn in `rect`: it is somewhere, and has
/// some width and some height.
fn has_room(rect: Rect) -> bool {
    [rect.x, rect.y, rect.width, rect.height]
        .iter()
        .all(|edge| edge.is_finite())
        && rect.width > 0.0
        && rect.height > 0.0
}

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
        let screen = self.changes_screen();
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

    /// What of the screen a column is drawn from, beside its view.
    fn changes_screen(&self) -> Screen {
        Screen {
            ui: self.ui.clone(),
            scale: self.ui_scale,
            ground: self.clear_color,
            style: self.default_style,
            cell: (self.atlas.cell_width, self.atlas.cell_height),
            ui_family: self.atlas.ui_family.clone(),
        }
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
