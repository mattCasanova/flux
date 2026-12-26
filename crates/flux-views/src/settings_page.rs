use std::path::Path;

use flux_drawlist::DrawList;
use flux_font::Measure;
use flux_math::{Padding, Point, Rect};
use flux_settings::{Place, Row};

use crate::constants::{PAGE_FIELD_PAD, PAGE_ROW};
use crate::hit::{Hit, PageHit};
use crate::menu::{MenuView, OpenMenu};
use crate::text_field::TextField;
use crate::view::{Context, View};

mod draw;
mod laid;

// How far apart two rows are: what a turn of the wheel is counted in.
pub const PAGE_ROW_HEIGHT: f32 = PAGE_ROW;

// The settings page as its keeper has it at this moment: where the person
// is on it, the rows of the section shown, each saying what the window
// has, and the field of the row being typed in.
#[derive(Clone, Copy, Debug)]
pub struct PageShown<'a> {
    pub place: Place,
    // All of the section's, in view or not.
    pub rows: &'a [Row],
    // By its place among them.
    pub typing: Option<(usize, &'a TextField)>,
    // Where the settings are saved. None where they are saved nowhere.
    pub file: Option<&'a Path>,
    // The list open under a row's control, by the row's place.
    pub list: Option<(usize, OpenMenu<'a>)>,
}

// The old Flux's page (`ui/page.rs`), in the whole main area: a column of
// sections at the left, and at the right the rows of the one shown, each a
// name over a line of what it is, with its control at its right end. Built
// for one draw or one hit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingsPage<'a>(pub(crate) PageShown<'a>);

impl<'a> SettingsPage<'a> {
    // What of the page is at a point of it.
    fn at(self, bounds: Rect, text: &dyn Measure, at: Point) -> PageHit {
        let laid = laid::out(bounds, &self.0, text);
        let on_a_row = laid.rows.iter().find_map(|row| {
            let part = row
                .control
                .parts()
                .into_iter()
                .find(|(place, _)| place.contains(at));
            part.map(|(_, part)| part)
                .or_else(|| row.rect.contains(at).then_some(flux_settings::Part::Body))
                .map(|part| PageHit::Row(row.index, part))
        });
        on_a_row
            .or_else(|| {
                let section = laid.sections.iter().position(|name| name.contains(at));
                section.map(PageHit::Section)
            })
            .unwrap_or(PageHit::Ground)
    }

    // Where the caret of the field typed in is, while its row is in view.
    pub(crate) fn caret_area(self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        let (typed_in, field) = self.0.typing?;
        let laid = laid::out(bounds, &self.0, context.text);
        let row = laid.rows.iter().find(|row| row.index == typed_in)?;
        field.caret_area(words_in(row.control.field()), context)
    }

    // The list that is open, clear of its row's control, while that row
    // is in view.
    pub(crate) fn list(self, bounds: Rect, text: &dyn Measure) -> Option<MenuView<'a>> {
        let (of, open) = self.0.list?;
        let laid = laid::out(bounds, &self.0, text);
        let row = laid.rows.iter().find(|row| row.index == of)?;
        Some(MenuView {
            open,
            anchor: row.control.field(),
            pane: bounds,
        })
    }
}

// How many rows a page in `bounds` shows at once: what a key that moves a
// screen of them moves by.
pub(crate) fn rows_that_fit(bounds: Rect, text: &dyn Measure) -> usize {
    laid::rows_that_fit(bounds, text)
}

// A field's words, inside its box.
const fn words_in(field: Rect) -> Rect {
    field.inset(Padding::new(PAGE_FIELD_PAD, 0.0))
}

impl View for SettingsPage<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let laid = laid::out(bounds, &self.0, context.text);
        let under = context
            .pointer
            .filter(|at| bounds.contains(*at))
            .map(|at| self.at(bounds, context.text, at));
        list.clip(bounds, |list| {
            draw::page(&self.0, &laid, under, context, list);
        });
    }

    // All of it is its own: there is no pane under it.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        bounds
            .contains(at)
            .then(|| Hit::Page(self.at(bounds, context.text, at)))
    }
}
