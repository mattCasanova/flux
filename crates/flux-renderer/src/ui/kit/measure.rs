//! Every size the kit's parts share, in points. A screen does not
//! carry a radius or a text size of its own: it comes from here, so
//! one edit changes it everywhere.

/// `points` as whole pixels on a screen of `scale` pixels to the
/// point: what an edge or a size is laid out at.
pub(crate) fn px(points: f32, scale: f32) -> f32 {
    (points * scale).round()
}

/// Corner radius of a row's highlight, a field, a button.
pub(crate) const RADIUS: f32 = 7.0;
/// Corner radius of a floating panel.
pub(crate) const PANEL_RADIUS: f32 = 10.0;
/// A row's main text, and the smaller line under it.
pub(crate) const LABEL_PT: f32 = 13.0;
pub(crate) const DETAIL_PT: f32 = 11.5;
/// Line widths: a hairline (a border, a divider), the ring around
/// the row or field the keyboard is on, and the ring of a hollow dot.
pub(crate) const HAIRLINE: f32 = 1.0;
pub(crate) const FOCUS_RING: f32 = 1.5;
pub(crate) const RING: f32 = 1.5;
/// A floating panel's shadow: how far it spreads, how far it falls,
/// and how dark it is.
pub(crate) const PANEL_SHADOW_BLUR: f32 = 28.0;
pub(crate) const PANEL_SHADOW_DROP: f32 = 10.0;
pub(crate) const PANEL_SHADOW_ALPHA: f32 = 0.5;
/// The faint mark behind a small thing to press under the pointer:
/// its corner, and how strongly the words' color shows in it.
pub(crate) const WASH_RADIUS: f32 = 4.0;
pub(crate) const HOVER_WASH: f32 = 0.18;

// ---- card ----

/// The card beside a sidebar entry: the space inside its edge, the
/// gap between it and the panel (and between its chip and lines),
/// the height of a line, and its narrowest and widest.
pub(crate) const CARD_PAD: f32 = 12.0;
pub(crate) const CARD_GAP: f32 = 8.0;
pub(crate) const CARD_ROW: f32 = 22.0;
pub(crate) const CARD_LEAST: f32 = 180.0;
pub(crate) const CARD_MOST: f32 = 440.0;
/// A line's icon and the gap after it.
pub(crate) const CARD_ICON: f32 = 13.0;
pub(crate) const CARD_ICON_GAP: f32 = 7.0;
/// The state chip: its height and the space inside each end.
pub(crate) const CHIP_HEIGHT: f32 = 20.0;
pub(crate) const CHIP_PAD: f32 = 8.0;

// ---- history panel ----

/// The space inside the panel's left and right edges; the heights of
/// its title row and of the row of keys under the commands.
pub(crate) const HISTORY_PAD: f32 = 12.0;
pub(crate) const HISTORY_TITLE_ROW: f32 = 28.0;
pub(crate) const HISTORY_HINT_ROW: f32 = 34.0;
/// A command's row: the terminal's line and this much more, and no
/// less than a row of the UI.
pub(crate) const HISTORY_ROW_PAD: f32 = 8.0;
pub(crate) const HISTORY_ROW_LEAST: f32 = 24.0;
/// The gap after a row's icon (twice this is kept clear before its
/// time), and the gap between one hint and the next.
pub(crate) const HISTORY_ICON_GAP: f32 = 8.0;
pub(crate) const HISTORY_HINT_GAP: f32 = 14.0;
/// The fewest cells of a command worth showing beside its time. In
/// a pane too narrow for that the time is left out.
pub(crate) const HISTORY_LEAST_COMMAND: usize = 16;

/// A key drawn as a key cap: its height, the space inside each end,
/// the gap after it, and its corner.
pub(crate) const KEYCAP_HEIGHT: f32 = 18.0;
pub(crate) const KEYCAP_PAD: f32 = 5.0;
pub(crate) const KEYCAP_GAP: f32 = 5.0;
pub(crate) const KEYCAP_RADIUS: f32 = 4.0;

// ---- completion menu ----

/// The space inside the card's edge, and inside each end of a row.
pub(crate) const MENU_PAD: f32 = 5.0;
pub(crate) const MENU_ROW_PAD: f32 = 8.0;
/// A row's icon, and the gap between a name and its kind.
pub(crate) const MENU_ICON: f32 = 14.0;
pub(crate) const MENU_LABEL_GAP: f32 = 12.0;
/// How near the card comes to its pane's edges and the cursor's row.
pub(crate) const MENU_MARGIN: f32 = 4.0;
/// The card's least width; the most cells a name is given, and the
/// fewest it keeps before the kind is dropped to make room.
pub(crate) const MENU_LEAST: f32 = 160.0;
pub(crate) const MENU_MOST_NAME: usize = 48;
pub(crate) const MENU_LEAST_NAME: usize = 8;
/// The card beside the menu: its width, the least it may be cut to
/// where room is short, and the most lines its path is wrapped onto.
pub(crate) const MENU_DETAIL_WIDTH: f32 = 300.0;
pub(crate) const MENU_DETAIL_LEAST: f32 = 150.0;
pub(crate) const MENU_DETAIL_PATH_LINES: usize = 3;

// ---- titlebar ----

/// The sidebar button's icon, and the space either side of it.
pub(crate) const TITLEBAR_ICON: f32 = 16.0;
pub(crate) const TITLEBAR_ICON_PAD: f32 = 6.0;

// ---- notice ----

/// The pill's height, the space inside each end, and the space
/// above it (also kept clear at each end of its strip).
pub(crate) const NOTICE_HEIGHT: f32 = 28.0;
pub(crate) const NOTICE_PAD: f32 = 14.0;
pub(crate) const NOTICE_MARGIN: f32 = 8.0;
pub(crate) const NOTICE_SHADOW_BLUR: f32 = 12.0;
pub(crate) const NOTICE_SHADOW_DROP: f32 = 4.0;
pub(crate) const NOTICE_SHADOW_ALPHA: f32 = 0.35;

// ---- sidebar ----

/// Space between the titlebar and the first entry.
pub(crate) const SIDEBAR_TOP_PAD: f32 = 6.0;
/// The band over the first entry: it holds the plus button.
pub(crate) const SIDEBAR_HEAD: f32 = 28.0;
/// The plus button: the square that can be pressed. Its icon is
/// `SIDEBAR_ICON`.
pub(crate) const SIDEBAR_PLUS: f32 = 22.0;
/// Height of one entry: a title line over a dim line.
pub(crate) const SIDEBAR_ENTRY: f32 = 46.0;
/// Space between the panel's edge and an entry's highlight, and
/// inside the highlight left and right of its content.
pub(crate) const SIDEBAR_ENTRY_INSET: f32 = 6.0;
pub(crate) const SIDEBAR_ENTRY_PAD: f32 = 10.0;
/// An entry's icon, and the gap between it and the entry's words.
pub(crate) const SIDEBAR_ICON: f32 = 16.0;
pub(crate) const SIDEBAR_ICON_GAP: f32 = 10.0;
/// A tab's status dot on the corner of its icon: its size, how far
/// it reaches past the icon's corner, and the ring of background
/// around it.
pub(crate) const STATUS_DOT: f32 = 8.0;
pub(crate) const STATUS_DOT_REACH: f32 = 3.0;
pub(crate) const STATUS_DOT_RING: f32 = 2.0;
/// The shadow the panel casts on the panes when it lies over them.
pub(crate) const SIDEBAR_SHADOW_BLUR: f32 = 18.0;
pub(crate) const SIDEBAR_SHADOW_REACH: f32 = 4.0;
pub(crate) const SIDEBAR_SHADOW_ALPHA: f32 = 0.4;
/// The gap between two entries' highlights.
pub(crate) const SIDEBAR_ENTRY_GAP: f32 = 1.0;
/// How far the open group's box pulls in the highlights inside it,
/// and so how much rounder its corners are than theirs.
pub(crate) const SIDEBAR_BOX_PULL: f32 = 2.0;
/// How strongly the open group's box is filled with the focused
/// color: a tint, well under a hovered row's.
pub(crate) const SIDEBAR_BOX_FILL: f32 = 0.25;
/// The space between a group's name, its count and its key.
pub(crate) const SIDEBAR_GROUP_GAP: f32 = 6.0;
/// The least width of the field a row's name is typed in: in a
/// narrower panel it reaches out over the panes.
pub(crate) const NAME_FIELD_LEAST: f32 = 140.0;
/// The bar along the foot of a working entry: how thick it is, how
/// far it stands off the entry's foot, and how much of the entry's
/// width the sliding piece takes.
pub(crate) const SWEEP_THICK: f32 = 2.0;
pub(crate) const SWEEP_LIFT: f32 = 3.0;
pub(crate) const SWEEP_PIECE: f32 = 0.35;
/// The sliding piece is a comet: a head this thick at its front, and
/// a tail drawn in this many steps, each fainter and a little
/// thinner than the one ahead of it, down to this thickness.
pub(crate) const SWEEP_HEAD: f32 = 4.0;
pub(crate) const SWEEP_TAIL_STEPS: usize = 14;
pub(crate) const SWEEP_TAIL_THIN: f32 = 1.0;
/// How strong the bar's track is next to the bar itself.
pub(crate) const SWEEP_TRACK_ALPHA: f32 = 0.18;
/// A close button: the square that can be pressed, and the icon in it.
pub(crate) const CLOSE_BUTTON: f32 = 18.0;
pub(crate) const CLOSE_ICON: f32 = 13.0;
/// Least space between an entry's text and its close button.
pub(crate) const CLOSE_GAP: f32 = 4.0;

// ---- pages (the settings screen) ----

/// The list of sections down the left: its width, the space inside
/// its edges, one entry's height, and the space above the first.
pub(crate) const PAGE_NAV_WIDTH: f32 = 176.0;
pub(crate) const PAGE_NAV_PAD: f32 = 10.0;
pub(crate) const PAGE_NAV_ROW: f32 = 30.0;
pub(crate) const PAGE_NAV_TOP: f32 = 18.0;
/// Space either side of the rows, and the most they spread to.
pub(crate) const PAGE_PAD: f32 = 30.0;
pub(crate) const PAGE_MAX_WIDTH: f32 = 680.0;
/// The heading over the rows: its text size, the space above it and
/// the space under it.
pub(crate) const HEADING_PT: f32 = 20.0;
pub(crate) const PAGE_HEADING_TOP: f32 = 26.0;
pub(crate) const PAGE_HEADING_GAP: f32 = 18.0;
/// One row's height, and how far its highlight reaches past its text.
pub(crate) const PAGE_ROW: f32 = 56.0;
pub(crate) const PAGE_ROW_PAD: f32 = 12.0;
/// The gap between two rows' highlights, the gap between two
/// section entries, and the least space between a row's text and
/// its control.
pub(crate) const PAGE_ROW_GAP: f32 = 4.0;
pub(crate) const PAGE_NAV_GAP: f32 = 2.0;
pub(crate) const PAGE_CONTROL_GAP: f32 = 16.0;
/// Space under the line at the foot of the section list.
pub(crate) const PAGE_FOOTER_BOTTOM: f32 = 14.0;

// ---- floating panels (palette, theme picker, shortcut sheet) ----

/// The title's text size, and the height of one row.
pub(crate) const PANEL_TITLE_PT: f32 = 15.0;
pub(crate) const PANEL_ROW: f32 = 22.0;
/// A panel is laid out on a grid of rows and narrow columns. A
/// column is this share of the label size: a little more than the UI
/// font's average letter, so a string of n letters nearly always
/// fits n columns. One that does not is cut when it is drawn.
pub(crate) const PANEL_UNIT_PER_TEXT: f32 = 0.5;
/// The search icon at the start of a search line.
pub(crate) const SEARCH_ICON: f32 = 14.0;
/// How far a search field reaches above and below its row.
pub(crate) const SEARCH_FIELD_BLEED: f32 = 5.0;
/// Least space between a label and the hint at its row's far end.
pub(crate) const HINT_GAP: f32 = 14.0;
/// Width of a text cursor, and the space before it.
pub(crate) const CARET: f32 = 1.5;
pub(crate) const CARET_GAP: f32 = 1.0;
/// How dark the window behind a panel is made.
pub(crate) const SCRIM_ALPHA: f32 = 0.45;

// ---- dialog ----

/// A box that asks a question: its width, the space inside its
/// edge, the gap under its title, the gap between its buttons, and
/// the least space kept between it and the window's edge.
pub(crate) const DIALOG_WIDTH: f32 = 440.0;
pub(crate) const DIALOG_PAD: f32 = 20.0;
/// The space inside its edge when the window has no room for more.
pub(crate) const DIALOG_PAD_TIGHT: f32 = 8.0;
pub(crate) const DIALOG_GAP: f32 = 8.0;
pub(crate) const DIALOG_BUTTON_GAP: f32 = 8.0;
pub(crate) const DIALOG_MARGIN: f32 = 12.0;

// ---- controls ----

/// The height every control but the toggle shares.
pub(crate) const CONTROL_HEIGHT: f32 = 26.0;
/// A toggle's track, and the space between the track and its knob.
pub(crate) const TOGGLE_WIDTH: f32 = 40.0;
pub(crate) const TOGGLE_HEIGHT: f32 = 22.0;
pub(crate) const TOGGLE_INSET: f32 = 3.0;
/// A stepper: each button, the room for the number between them, and
/// the size of the − and + on the buttons.
pub(crate) const STEPPER_BUTTON: f32 = 26.0;
pub(crate) const STEPPER_VALUE: f32 = 88.0;
pub(crate) const STEPPER_MARK_PT: f32 = 15.0;
/// A text field: its width, the space inside each end, and the room
/// kept at the end of its text for the text cursor.
pub(crate) const FIELD_WIDTH: f32 = 170.0;
pub(crate) const FIELD_PAD: f32 = 9.0;
pub(crate) const FIELD_CARET_ROOM: f32 = 3.0;
/// How tall the mark behind selected text in a field is, as a
/// multiple of the text's size.
pub(crate) const SELECTION_PER_TEXT: f32 = 1.25;
/// A pick-from-list: the space inside each end and around its
/// chevron, and the chevron.
pub(crate) const CHOICE_PAD: f32 = 10.0;
pub(crate) const CHEVRON: f32 = 14.0;
/// A button: the space inside each end.
pub(crate) const BUTTON_PAD: f32 = 14.0;
/// A color swatch, its corner radius, the gap to its hex field, and
/// the hex field's width.
pub(crate) const SWATCH: f32 = 22.0;
pub(crate) const SWATCH_RADIUS: f32 = 5.0;
pub(crate) const SWATCH_GAP: f32 = 10.0;
pub(crate) const HEX_FIELD_WIDTH: f32 = 96.0;

// ---- changes column ----

/// The strip at the top of the changes column: tall enough for its
/// title over a line of note.
pub(crate) const CHANGES_TITLE_ROW: f32 = 40.0;
/// Space between the column's edges and its cards, and inside each
/// end of a card.
pub(crate) const CHANGES_PAD: f32 = 10.0;
pub(crate) const CHANGES_CARD_PAD: f32 = 6.0;
/// The gap between the parts of a card's header, and between its
/// two buttons.
pub(crate) const CHANGES_GAP: f32 = 6.0;
pub(crate) const CHANGES_BUTTON_GAP: f32 = 2.0;
/// The icon on a header's chevron and buttons. A row shorter than
/// this has a smaller one.
pub(crate) const CHANGES_ICON: f32 = 12.0;
/// The scrollbar: how wide it is, and the least height of its thumb.
pub(crate) const CHANGES_SCROLLBAR: f32 = 4.0;
pub(crate) const CHANGES_THUMB_LEAST: f32 = 16.0;
/// The icon over the note of a column with no rows.
pub(crate) const CHANGES_EMPTY_ICON: f32 = 24.0;
/// The fewest cells of a line's text kept beside the words that say
/// it has no newline: with less room, the words are left off.
pub(crate) const CHANGES_LEAST_TEXT: usize = 8;
/// The fewest cells of a header's note worth showing.
pub(crate) const CHANGES_LEAST_NOTE: usize = 4;
/// The fewest digits a column of line numbers is wide.
pub(crate) const CHANGES_LEAST_DIGITS: usize = 3;
/// The most digits a column of line numbers is wide: as many as the
/// largest number there is, on a 64-bit machine.
pub(crate) const CHANGES_MOST_DIGITS: usize = 20;

// ---- footer strip ----

/// The space in from each end of the strip, and between two chips.
pub(crate) const FOOTER_PAD: f32 = 10.0;
pub(crate) const FOOTER_GAP: f32 = 8.0;
/// The space inside each end of a chip, its icon, and the gap
/// between the icon and the words.
pub(crate) const FOOTER_CHIP_PAD: f32 = 10.0;
pub(crate) const FOOTER_ICON: f32 = 13.0;
pub(crate) const FOOTER_ICON_GAP: f32 = 6.0;
/// The space above and below a chip's words, inside its box.
pub(crate) const FOOTER_CHIP_PAD_Y: f32 = 10.0;
/// The space between a chip's box and the strip's top and foot.
pub(crate) const FOOTER_INSET: f32 = 5.0;
/// The round of a chip's corners.
pub(crate) const FOOTER_RADIUS: f32 = 5.0;
/// How strong a chip's ground is, of its words' plain color, and
/// under the pointer; and its edge under the pointer, of its own
/// color.
pub(crate) const FOOTER_LIFT: f32 = 0.05;
pub(crate) const FOOTER_HOVER_LIFT: f32 = 0.1;
pub(crate) const FOOTER_HOVER_EDGE: f32 = 0.6;
/// The fewest cells a chip is cut to: shorter, it is left off.
pub(crate) const FOOTER_LEAST_TEXT: usize = 4;
