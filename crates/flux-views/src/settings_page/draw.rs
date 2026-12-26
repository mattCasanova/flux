use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Outline, Text};
use flux_font::{Font, Weight};
use flux_math::{Point, Rect};
use flux_settings::{Control, Part, Row, SECTIONS};

use super::laid::{ControlPlace, HEADING, Laid, RowPlace, middle};
use super::{PageShown, words_in};
use crate::constants::{
    CHOICE_MARK, FOCUS_RING, LINE, PAGE_CONTROL_GAP, PAGE_FIELD_PAD, PAGE_FOOT_BOTTOM,
    PAGE_NAV_PAD, PAGE_NO_FILE, PAGE_RADIUS, SECOND_TEXT_SIZE, STEPPER_LESS, STEPPER_MARK_SIZE,
    STEPPER_MORE, SWATCH_RADIUS, TEXT_SIZE, TOGGLE_INSET, TOGGLE_KNOB,
};
use crate::fit;
use crate::hit::PageHit;
use crate::one_line::path_said;
use crate::view::{Context, View as _};

const LABEL: Font = Font::ui(TEXT_SIZE, Weight::Regular);
const CHOSEN: Font = Font::ui(TEXT_SIZE, Weight::Semibold);
const DETAIL: Font = Font::ui(SECOND_TEXT_SIZE, Weight::Regular);
const MARK: Font = Font::ui(STEPPER_MARK_SIZE, Weight::Regular);

// What draws one page: where its parts are, what the pointer is on, and
// the list it is drawn into.
struct Painter<'a, 'l> {
    page: &'a PageShown<'a>,
    under: Option<PageHit>,
    context: Context<'a>,
    list: &'l mut DrawList,
}

pub(super) fn page(
    page: &PageShown<'_>,
    laid: &Laid,
    under: Option<PageHit>,
    context: Context<'_>,
    list: &mut DrawList,
) {
    let mut painter = Painter {
        page,
        under,
        context,
        list,
    };
    painter.nav(laid);
    painter.heading(laid);
    for row in &laid.rows {
        if let Some(says) = page.rows.get(row.index) {
            painter.row(laid, row, says);
        }
    }
}

impl Painter<'_, '_> {
    fn write(&mut self, content: String, origin: Point, font: Font, color: Color) {
        self.list.text(Text {
            content,
            origin,
            font,
            color,
        });
    }

    // One line cut to `room`, in the middle of `within`'s height.
    fn line(
        &mut self,
        said: &str,
        font: Font,
        color: Color,
        (left, room, within): (f32, f32, Rect),
    ) {
        let text = self.context.text;
        if let Some(cut) = fit::cut(said, font, room, text) {
            let top = middle(within, text.line_height(font));
            self.write(cut, Point::new(left, top), font, color);
        }
    }

    fn nav(&mut self, laid: &Laid) {
        let ui = &self.context.theme.ui;
        let nav = laid.nav;
        self.list.rect(nav, ui.tab_bg);
        let edge = Rect::new(nav.right() - LINE, nav.origin.y, LINE, nav.size.height);
        self.list.rect(edge, ui.divider);
        for (index, (name, section)) in laid.sections.iter().zip(SECTIONS).enumerate() {
            let chosen = index == self.page.place.section();
            let pointed_at = self.under == Some(PageHit::Section(index));
            let mark = if chosen {
                Some(ui.tab_focused_bg)
            } else {
                pointed_at.then(|| ui.tab_bg.between(ui.tab_focused_bg))
            };
            if let Some(mark) = mark {
                self.list.rounded(*name, PAGE_RADIUS, mark);
            }
            let (font, ink) = if chosen {
                (CHOSEN, ui.tab_focused_text)
            } else {
                (LABEL, ui.tab_text)
            };
            let room = 2.0_f32.mul_add(-PAGE_NAV_PAD, name.size.width);
            self.line(
                section.name,
                font,
                ink,
                (name.origin.x + PAGE_NAV_PAD, room, *name),
            );
        }
        self.foot(nav);
    }

    // The dim line at the foot of the list: where the settings are saved.
    fn foot(&mut self, nav: Rect) {
        let text = self.context.text;
        let room = 4.0_f32.mul_add(-PAGE_NAV_PAD, nav.size.width);
        let said = match self.page.file {
            Some(file) => {
                let file = path_said(file, self.context.home);
                fit::cut_path(&file, DETAIL, room, text)
            }
            None => fit::cut(PAGE_NO_FILE, DETAIL, room, text),
        };
        let Some(said) = said else {
            return;
        };
        let origin = Point::new(
            2.0_f32.mul_add(PAGE_NAV_PAD, nav.origin.x),
            nav.bottom() - text.line_height(DETAIL) - PAGE_FOOT_BOTTOM,
        );
        self.write(said, origin, DETAIL, self.context.theme.ui.input_dim);
    }

    // The section's name over its rows and, level with it at the column's
    // right, how many rows are off the page.
    fn heading(&mut self, laid: &Laid) {
        let text = self.context.text;
        let ui = &self.context.theme.ui;
        let column = laid.column;
        let band = Rect::new(
            column.left,
            column.heading_top,
            column.width,
            text.line_height(HEADING),
        );
        if let Some(section) = SECTIONS.get(self.page.place.section()) {
            self.line(
                section.name,
                HEADING,
                ui.input_text,
                (column.left, column.width, band),
            );
        }
        let note = match (laid.above, laid.below) {
            (0, 0) => return,
            (0, below) => format!("{below} more below"),
            (above, 0) => format!("{above} more above"),
            (above, below) => format!("{above} more above \u{b7} {below} more below"),
        };
        let left = band.right() - text.width(&note, DETAIL);
        self.line(&note, DETAIL, ui.input_dim, (left, column.width, band));
    }

    fn row(&mut self, laid: &Laid, place: &RowPlace, says: &Row) {
        let theme = self.context.theme;
        let ui = &theme.ui;
        let faint = theme.background.between(ui.popup_selected_bg);
        let pointed_at = match self.under {
            Some(PageHit::Row(index, part)) if index == place.index => Some(part),
            _ => None,
        };
        let has_the_keys = self.page.place.focus() == Some(place.index);
        let ring = has_the_keys.then_some(Outline {
            width: FOCUS_RING,
            color: ui.accent,
        });
        if has_the_keys || pointed_at.is_some() {
            self.list.outlined(place.rect, PAGE_RADIUS, faint, ring);
        }
        self.control(place, &says.control, pointed_at);
        self.words(laid, place, says);
    }

    // Its name over what it is, the two in the middle of the row's height,
    // in what the control leaves.
    fn words(&mut self, laid: &Laid, place: &RowPlace, says: &Row) {
        let text = self.context.text;
        let ui = &self.context.theme.ui;
        let left = laid.column.left;
        let room = (place.control.left() - PAGE_CONTROL_GAP - left).max(0.0);
        let detail = says.setting.detail();
        let first = text.line_height(LABEL);
        // A row with no second line has its name in the middle.
        let second = if detail.is_empty() {
            0.0
        } else {
            text.line_height(DETAIL)
        };
        let top = middle(place.rect, first + second);
        let above = Rect::new(left, top, room, first);
        let under = Rect::new(left, top + first, room, second);
        self.line(
            &says.setting.label(),
            LABEL,
            ui.input_text,
            (left, room, above),
        );
        if !detail.is_empty() {
            self.line(detail, DETAIL, ui.input_dim, (left, room, under));
        }
    }

    fn control(&mut self, place: &RowPlace, control: &Control, pointed_at: Option<Part>) {
        match (place.control, control) {
            (ControlPlace::Toggle(track), Control::Toggle(on)) => self.toggle(track, *on),
            (ControlPlace::Stepper { less, number, more }, Control::Stepper(value)) => {
                self.button(less, STEPPER_LESS, pointed_at == Some(Part::Less));
                self.button(more, STEPPER_MORE, pointed_at == Some(Part::More));
                if !self.typed_in(place.index, number) {
                    let wide = self.context.text.width(value, LABEL);
                    let left = number.origin.x + ((number.size.width - wide) / 2.0).max(0.0);
                    let ink = self.context.theme.ui.input_text;
                    self.line(value, LABEL, ink, (left, number.size.width, number));
                }
            }
            (ControlPlace::Text(field), Control::Text(value)) => {
                if !self.typed_in(place.index, field) {
                    self.pressable(field, pointed_at == Some(Part::Control));
                    // Its end kept in view, as while it is typed.
                    let words = words_in(field);
                    let text = self.context.text;
                    let shown = fit::tail(value, LABEL, words.size.width, text).to_owned();
                    let top = middle(field, text.line_height(LABEL));
                    let ink = self.context.theme.ui.input_text;
                    self.write(shown, Point::new(words.origin.x, top), LABEL, ink);
                }
            }
            (ControlPlace::Choice(field), Control::Choice(value)) => {
                self.choice(field, value, pointed_at == Some(Part::Control));
            }
            (ControlPlace::Swatch { swatch, code }, Control::Swatch(value)) => {
                let typed = self.typed_in(place.index, code);
                if !typed {
                    self.pressable(code, pointed_at == Some(Part::Control));
                    let ink = self.context.theme.ui.input_text;
                    let words = words_in(code);
                    self.line(value, LABEL, ink, (words.origin.x, words.size.width, code));
                }
                self.swatch(swatch, place.index, value);
            }
            (laid, _) => {
                log::error!("a row's control, {control:?}, is laid out as {laid:?}: not drawn");
            }
        }
    }

    // What is chosen, and at its right the mark of a list that opens.
    fn choice(&mut self, field: Rect, value: &str, pointed_at: bool) {
        self.pressable(field, pointed_at);
        let ui = &self.context.theme.ui;
        let words = words_in(field);
        let room = (words.size.width - CHOICE_MARK - PAGE_FIELD_PAD).max(0.0);
        self.line(value, LABEL, ui.input_text, (words.origin.x, room, field));
        let mark = Rect::new(
            words.right() - CHOICE_MARK,
            middle(field, CHOICE_MARK),
            CHOICE_MARK,
            CHOICE_MARK,
        );
        self.list.icon(Icon::ChevronDown, mark, ui.input_dim);
    }

    // The color itself, whatever shows through it left out, and ringed so
    // that one the color of the page is seen. What is typed in its row
    // shows as a color as soon as it is one: the old Flux's.
    fn swatch(&mut self, place: Rect, row: usize, code: &str) {
        let typing = self.page.typing.filter(|(typed_in, _)| *typed_in == row);
        let typed = typing.and_then(|(_, field)| Color::from_hex(field.text().trim()));
        let Some(color) = typed.or_else(|| Color::from_hex(code)) else {
            log::error!("a color's row holds what is no color's code: its swatch is not drawn");
            return;
        };
        let edge = Outline {
            width: LINE,
            color: self.context.theme.ui.divider,
        };
        self.list
            .outlined(place, SWATCH_RADIUS, color.with_alpha(1.0), Some(edge));
    }

    // The field of the row being typed in, ringed, in `place`. False where
    // that is another row, and nothing is drawn.
    fn typed_in(&mut self, row: usize, place: Rect) -> bool {
        let Some((_, field)) = self.page.typing.filter(|(typed_in, _)| *typed_in == row) else {
            return false;
        };
        let ui = &self.context.theme.ui;
        let ring = Outline {
            width: FOCUS_RING,
            color: ui.accent,
        };
        self.list
            .outlined(place, PAGE_RADIUS, ui.popup_bg, Some(ring));
        field.draw(words_in(place), self.context, self.list);
        true
    }

    // A track in the accent color when on, its knob at the far end.
    fn toggle(&mut self, track: Rect, on: bool) {
        let ui = &self.context.theme.ui;
        let tall = track.size.height;
        let ground = if on { ui.accent } else { ui.divider };
        self.list.rounded(track, tall / 2.0, ground);
        let knob = 2.0_f32.mul_add(-TOGGLE_INSET, tall);
        let left = if on {
            track.right() - TOGGLE_INSET - knob
        } else {
            track.origin.x + TOGGLE_INSET
        };
        let place = Rect::new(left, track.origin.y + TOGGLE_INSET, knob, knob);
        self.list.rounded(place, knob / 2.0, TOGGLE_KNOB);
    }

    // The box of what can be pressed: lighter under the pointer.
    fn pressable(&mut self, place: Rect, pointed_at: bool) {
        let ui = &self.context.theme.ui;
        let ground = if pointed_at {
            ui.popup_bg.between(ui.popup_selected_bg)
        } else {
            ui.popup_bg
        };
        let edge = Outline {
            width: LINE,
            color: ui.divider,
        };
        self.list.outlined(place, PAGE_RADIUS, ground, Some(edge));
    }

    fn button(&mut self, place: Rect, mark: &str, pointed_at: bool) {
        self.pressable(place, pointed_at);
        let wide = self.context.text.width(mark, MARK);
        let left = place.origin.x + (place.size.width - wide) / 2.0;
        let ink = self.context.theme.ui.input_text;
        self.line(mark, MARK, ink, (left, place.size.width, place));
    }
}
