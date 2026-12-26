use flux_font::{Font, Measure, Weight};
use flux_math::Rect;
use flux_math::num::{f64_from_f32, floor_usize};
use flux_settings::{Control, Part, SECTIONS};

use super::PageShown;
use crate::constants::{
    CONTROL_HEIGHT, PAGE_CHOICE_WIDTH, PAGE_CODE_WIDTH, PAGE_FIELD_WIDTH, PAGE_HEADING_GAP,
    PAGE_HEADING_SIZE, PAGE_HEADING_TOP, PAGE_MOST_WIDTH, PAGE_NAV_GAP, PAGE_NAV_PAD, PAGE_NAV_ROW,
    PAGE_NAV_SHARE, PAGE_NAV_TOP, PAGE_NAV_WIDTH, PAGE_PAD, PAGE_ROW, PAGE_ROW_GAP, PAGE_ROW_PAD,
    STEPPER_BUTTON, STEPPER_VALUE, SWATCH, SWATCH_GAP, TOGGLE_HEIGHT, TOGGLE_WIDTH,
};

pub(super) const HEADING: Font = Font::ui(PAGE_HEADING_SIZE, Weight::Semibold);

// Where everything on the page is, for a draw and for a hit alike, so a
// press lands on what was drawn there.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Laid {
    pub(super) nav: Rect,
    // A section's name each, down to the last that fits whole.
    pub(super) sections: Vec<Rect>,
    pub(super) column: Column,
    // Those in view.
    pub(super) rows: Vec<RowPlace>,
    // How many are off the page above them, and below.
    pub(super) above: usize,
    pub(super) below: usize,
}

// The rows' column: its left edge and its width, and where its heading's
// line starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Column {
    pub(super) left: f32,
    pub(super) width: f32,
    pub(super) heading_top: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RowPlace {
    // Among all of the section's.
    pub(super) index: usize,
    // Its mark, which reaches a little past the column at each side.
    pub(super) rect: Rect,
    pub(super) control: ControlPlace,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ControlPlace {
    Toggle(Rect),
    Stepper {
        less: Rect,
        number: Rect,
        more: Rect,
    },
    Text(Rect),
    Choice(Rect),
    // A color's code, and the color itself at its left.
    Swatch {
        swatch: Rect,
        code: Rect,
    },
}

impl ControlPlace {
    // Against `right`, in the middle of a row's height.
    fn of(control: &Control, right: f32, row: Rect) -> Self {
        let boxed = |ends_at: f32, width: f32| {
            Rect::new(
                ends_at - width,
                middle(row, CONTROL_HEIGHT),
                width,
                CONTROL_HEIGHT,
            )
        };
        match control {
            Control::Toggle(_) => Self::Toggle(Rect::new(
                right - TOGGLE_WIDTH,
                middle(row, TOGGLE_HEIGHT),
                TOGGLE_WIDTH,
                TOGGLE_HEIGHT,
            )),
            Control::Stepper(_) => {
                let more = boxed(right, STEPPER_BUTTON);
                let number = boxed(more.origin.x, STEPPER_VALUE);
                let less = boxed(number.origin.x, STEPPER_BUTTON);
                Self::Stepper { less, number, more }
            }
            Control::Text(_) => Self::Text(boxed(right, PAGE_FIELD_WIDTH)),
            Control::Choice(_) => Self::Choice(boxed(right, PAGE_CHOICE_WIDTH)),
            Control::Swatch(_) => {
                let code = boxed(right, PAGE_CODE_WIDTH);
                let left = code.origin.x - SWATCH_GAP - SWATCH;
                let swatch = Rect::new(left, middle(row, SWATCH), SWATCH, SWATCH);
                Self::Swatch { swatch, code }
            }
        }
    }

    // What of it can be pressed, and where.
    pub(super) fn parts(self) -> Vec<(Rect, Part)> {
        match self {
            Self::Toggle(place) | Self::Text(place) | Self::Choice(place) => {
                vec![(place, Part::Control)]
            }
            Self::Stepper { less, number, more } => vec![
                (less, Part::Less),
                (number, Part::Control),
                (more, Part::More),
            ],
            Self::Swatch { swatch, code } => {
                vec![(swatch, Part::Control), (code, Part::Control)]
            }
        }
    }

    // What is beside it on the row ends before this.
    pub(super) const fn left(self) -> f32 {
        match self {
            Self::Toggle(place) | Self::Text(place) | Self::Choice(place) => place.origin.x,
            Self::Stepper { less, .. } => less.origin.x,
            Self::Swatch { swatch, .. } => swatch.origin.x,
        }
    }

    // The part that is typed in, where it is.
    pub(super) const fn field(self) -> Rect {
        match self {
            Self::Toggle(place) | Self::Text(place) | Self::Choice(place) => place,
            Self::Stepper { number, .. } => number,
            Self::Swatch { code, .. } => code,
        }
    }
}

pub(super) fn middle(of: Rect, tall: f32) -> f32 {
    of.origin.y + (of.size.height - tall) / 2.0
}

// From the page's top to its first row.
fn over_the_rows(text: &dyn Measure) -> f32 {
    PAGE_HEADING_TOP + text.line_height(HEADING) + PAGE_HEADING_GAP
}

// One at least, as the old Flux had it: a page too short for a row has
// its first cut at the foot, and its keys still move by one.
pub(super) fn rows_that_fit(bounds: Rect, text: &dyn Measure) -> usize {
    let room = bounds.size.height - over_the_rows(text);
    floor_usize(f64_from_f32(room / PAGE_ROW)).max(1)
}

fn sections(nav: Rect) -> Vec<Rect> {
    let first = Rect::new(
        nav.origin.x + PAGE_NAV_PAD,
        nav.origin.y + PAGE_NAV_TOP,
        2.0_f32.mul_add(-PAGE_NAV_PAD, nav.size.width).max(0.0),
        PAGE_NAV_ROW - PAGE_NAV_GAP,
    );
    below_each_other(first, PAGE_NAV_ROW)
        .take(SECTIONS.len())
        .take_while(|name| name.bottom() <= nav.bottom())
        .collect()
}

fn below_each_other(first: Rect, apart: f32) -> impl Iterator<Item = Rect> {
    std::iter::successors(Some(first), move |above| {
        Some(Rect::new(
            above.origin.x,
            above.origin.y + apart,
            above.size.width,
            above.size.height,
        ))
    })
}

pub(super) fn out(bounds: Rect, page: &PageShown<'_>, text: &dyn Measure) -> Laid {
    let nav = Rect::new(
        bounds.origin.x,
        bounds.origin.y,
        PAGE_NAV_WIDTH.min(bounds.size.width * PAGE_NAV_SHARE),
        bounds.size.height,
    );
    let left = nav.right() + PAGE_PAD;
    let column = Column {
        left,
        width: (bounds.right() - PAGE_PAD - left).clamp(0.0, PAGE_MOST_WIDTH),
        heading_top: bounds.origin.y + PAGE_HEADING_TOP,
    };
    let first = Rect::new(
        column.left - PAGE_ROW_PAD,
        bounds.origin.y + over_the_rows(text),
        2.0_f32.mul_add(PAGE_ROW_PAD, column.width),
        PAGE_ROW - PAGE_ROW_GAP,
    );
    let fits = rows_that_fit(bounds, text);
    let above = page.place.first_row().min(page.rows.len());
    let in_view = page.rows.iter().enumerate().skip(above).take(fits);
    let rows: Vec<RowPlace> = in_view
        .zip(below_each_other(first, PAGE_ROW))
        .map(|((index, row), rect)| RowPlace {
            index,
            rect,
            control: ControlPlace::of(&row.control, rect.right() - PAGE_ROW_PAD, rect),
        })
        .collect();
    Laid {
        nav,
        sections: sections(nav),
        column,
        below: page.rows.len() - above - rows.len(),
        above,
        rows,
    }
}
