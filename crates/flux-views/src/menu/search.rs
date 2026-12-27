use flux_drawlist::{DrawList, Icon, Outline};
use flux_math::Rect;

use super::MenuSearch;
use super::kind::SAYS;
use crate::card::{Ink, line, middle};
use crate::constants::{
    CARET_GAP, CARET_PER_TEXT, CARET_ROOM, CARET_WIDTH, LINE, MENU_ICON, MENU_ICON_GAP,
    MENU_LABEL_GAP, MENU_ROW_PADDING, MENU_ROW_RADIUS, TEXT_SIZE,
};
use crate::fit;
use crate::view::Context;

// The title's line as a field: a magnifier, what is looked for with a caret
// after it, and the title at the right. The end of what is looked for stays in
// view, as in a field. Its ground is the pane's own, lighter than the card's,
// with the accent around it, so it reads as the place the keys go.
pub(super) fn search_line(
    search: MenuSearch<'_>,
    (title, place): (String, Rect),
    context: Context<'_>,
    list: &mut DrawList,
) {
    let (ui, text) = (&context.theme.ui, context.text);
    let edge = Outline {
        width: LINE,
        color: ui.accent,
    };
    list.outlined(place, MENU_ROW_RADIUS, context.theme.background, Some(edge));
    let icon_left = place.origin.x + MENU_ROW_PADDING;
    let icon = Rect::new(icon_left, middle(place, MENU_ICON), MENU_ICON, MENU_ICON);
    list.icon(Icon::Search, icon, ui.accent);
    let left = icon.right() + MENU_ICON_GAP;
    let title_left = place.right() - MENU_ROW_PADDING - text.width(&title, SAYS);
    let room = (title_left - MENU_LABEL_GAP - left - CARET_ROOM).max(0.0);
    let lead = fit::tail(search.looked_for, SAYS, room, text);
    let caret = left + text.width(lead, SAYS);
    if !lead.is_empty() {
        let ink = Ink(SAYS, ui.input_text);
        list.text(line(lead.to_owned(), left, place, ink, text));
    }
    let tall = (TEXT_SIZE * CARET_PER_TEXT).round();
    let bar = Rect::new(caret + CARET_GAP, middle(place, tall), CARET_WIDTH, tall);
    list.rect(bar, context.theme.cursor);
    if search.looked_for.is_empty() {
        let after = caret + CARET_ROOM + CARET_GAP;
        let left_over = title_left - MENU_LABEL_GAP - after;
        if let Some(said) = fit::cut(search.placeholder, SAYS, left_over, text) {
            list.text(line(said, after, place, Ink(SAYS, ui.input_dim), text));
        }
    }
    if title_left > left {
        list.text(line(
            title,
            title_left,
            place,
            Ink(SAYS, ui.input_dim),
            text,
        ));
    }
}
