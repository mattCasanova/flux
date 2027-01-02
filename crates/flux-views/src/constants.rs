use std::time::Duration;

use flux_color::Color;
use flux_drawlist::Shadow;

// The old Flux's title bar: its height, and its sidebar button's
// 16-point icon with the room on each side of it.
pub(crate) const TITLE_BAR_HEIGHT: f32 = 34.0;
// Its two buttons are at its far end: how far in from the window's corner
// the last is, and how far apart the two are, so that the mark behind one
// never touches the other's (Matt, 2026-12-28; the numbers are to tune).
pub(crate) const TITLE_BAR_END_GAP: f32 = 14.0;
pub(crate) const TITLE_BAR_BUTTON_GAP: f32 = 6.0;
pub(crate) const ICON_SIZE: f32 = 16.0;
pub(crate) const ICON_PADDING: f32 = 6.0;
// The old Flux's mark behind an icon button: the icon's own color,
// this thin, with corners this round.
pub(crate) const WASH_ALPHA: f32 = 0.18;
pub(crate) const WASH_RADIUS: f32 = 4.0;
// The mark behind an `IconButton` is smaller than the button, so the
// title bar shows above and below it, and it has no edge (Matt,
// 2027-01-01; the number is to tune).
pub(crate) const WASH_PADDING: f32 = 4.0;
// How near a floating card comes to the edges of what it floats over, and a
// menu to what it is for.
pub(crate) const CARD_MARGIN: f32 = 4.0;
// The old Flux's shadow under what floats: how far it spreads, how far it
// falls, and how dark it is.
pub(crate) const CARD_SHADOW: Shadow = Shadow {
    blur: 28.0,
    right: 0.0,
    down: 10.0,
    color: Color::new(0.0, 0.0, 0.0, 0.5),
};
// The old Flux had no tooltips, so these are Flux's own: smaller text
// than a row's, the room around it, between a name and its keys, and
// under the button.
pub(crate) const TOOLTIP_TEXT_SIZE: f32 = 12.0;
pub(crate) const TOOLTIP_PADDING_X: f32 = 8.0;
pub(crate) const TOOLTIP_PADDING_Y: f32 = 5.0;
pub(crate) const TOOLTIP_GAP: f32 = 8.0;
pub(crate) const TOOLTIP_DROP: f32 = 4.0;
pub(crate) const TOOLTIP_RADIUS: f32 = 6.0;
// The old Flux's notice: the pill's height, the room inside each end
// of it, the room above it (kept clear at each end of the main area
// too), its corners, and the mark where its words are cut.
pub(crate) const NOTICE_HEIGHT: f32 = 28.0;
pub(crate) const NOTICE_PADDING: f32 = 14.0;
pub(crate) const NOTICE_MARGIN: f32 = 8.0;
pub(crate) const NOTICE_RADIUS: f32 = 7.0;
pub(crate) const NOTICE_SHADOW: Shadow = Shadow {
    blur: 12.0,
    right: 0.0,
    down: 4.0,
    color: Color::new(0.0, 0.0, 0.0, 0.35),
};
pub(crate) const CUT_MARK: char = '…';
// What stands for a character that would not show as itself, or is no text.
pub(crate) const NO_TEXT: char = '\u{fffd}';
// The most characters of a folder, a branch or a command that a line is
// made of: more than fit a sidebar or a header of any screen, but one of
// very narrow letters.
pub(crate) const MOST_CHARACTERS: usize = 500;
// The lines under the title bar and down the sidebar's edge, in the
// gaps between panes and round the pane in focus.
pub(crate) const LINE: f32 = 1.0;
// The least a pane may be, in the terminal's cells: a drag of a gap
// leaves it this, and no split makes one smaller. The old Flux's
// (`PaneFloor`): 20 columns of the shell's text, and 2 rows of
// output over the box.
pub(crate) const LEAST_PANE_COLUMNS: u16 = 20;
pub(crate) const LEAST_PANE_ROWS: u16 = 2;
// The old Flux's half a cell over the least: a split's ratio is kept
// as a share, and the share times the room can come back a hair
// under 20 cells, which would fit 19.
pub(crate) const PANE_FLOOR_SLACK: f32 = 0.5;
// The least a shell is ever told, in a place smaller than a cell
// too: a terminal of no columns or no rows is none.
pub(crate) const LEAST_GRID_COLUMNS: u16 = 1;
pub(crate) const LEAST_GRID_ROWS: u16 = 1;
// The old Flux's: a pane within this of its room's edge is at it.
pub(crate) const PANE_EDGE_SLACK: f32 = 1.0;
// The sidebar's head, from Matt's picture of 2026-12-20: a band as
// tall as the title bar with a line under it, the search field from
// this far inside its left, and the plus at its right. The rows start
// a gap below it.
pub(crate) const SIDEBAR_HEAD: f32 = 34.0;
pub(crate) const SIDEBAR_HEAD_INSET: f32 = 8.0;
pub(crate) const SIDEBAR_TOP_PADDING: f32 = 6.0;
// The old Flux's: how far either side of the sidebar's right edge a
// press still takes hold of it.
pub(crate) const SIDEBAR_EDGE_REACH: f32 = 3.0;
// The old Flux's: the narrowest and widest a drag of its edge makes
// the sidebar. The settings file may say less or more.
pub(crate) const SIDEBAR_DRAG_WIDTHS: (f32, f32) = (120.0, 480.0);
pub(crate) const SEARCH_PLACEHOLDER: &str = "Search tabs...";
pub(crate) const NO_TAB_FOUND: &str = "No tab found";
// The ends of a line that are not control characters: what is one line
// has neither.
pub(crate) const LINE_BREAKS: [char; 2] = ['\u{2028}', '\u{2029}'];
// A text field: between its icon and its words, and between it and
// what is beside it.
pub(crate) const FIELD_GAP: f32 = 4.0;
// The old Flux's text cursor: its width, the space before it, the
// room kept for it at the field's end, and its height against the
// text's size.
pub(crate) const CARET_WIDTH: f32 = 1.5;
pub(crate) const CARET_GAP: f32 = 1.0;
pub(crate) const CARET_ROOM: f32 = 3.0;
pub(crate) const CARET_PER_TEXT: f32 = 1.25;
// Flux's own, as the old Flux had no input methods: the line under
// text one is putting together, at the foot of the line's box, and
// the thicker one under the part it marks, as a Mac draws them.
pub(crate) const COMPOSING_LINE: f32 = 1.0;
pub(crate) const COMPOSING_MARKED_LINE: f32 = 2.0;
// A pane's cursor. The old Flux's underline: a line along the
// cell's foot, this share of the cell's height and never under
// this many points, which were its two pixels at a scale of 1. A
// bar down the cell's left edge, which the old Flux had none of,
// is as thick.
pub(crate) const CURSOR_LINE_PER_CELL: f32 = 0.12;
pub(crate) const CURSOR_LINE_LEAST: f32 = 2.0;
// A line under a terminal's text or through it, as a program asked
// for it: this share of the cell's height, a point at the sizes a
// person reads at, and never under a point.
pub(crate) const TEXT_LINE_PER_CELL: f32 = 0.06;
pub(crate) const TEXT_LINE_LEAST: f32 = 1.0;
// A side of the border drawn where nobody is typing: a hairline, as
// the lines between panes are.
pub(crate) const CURSOR_BORDER: f32 = 1.0;
// A command's header, the strip above its prompt: its height, its text,
// the room between two parts of it (the old Flux's), and the dot of one
// that runs.
pub(crate) const HEADER_HEIGHT: f32 = 22.0;
// Its text is so much smaller than the terminal's, and no smaller or
// larger than these: the strip is one height at every size.
pub(crate) const HEADER_SMALLER: f32 = 2.0;
pub(crate) const HEADER_TEXT_LEAST: f32 = 8.0;
pub(crate) const HEADER_TEXT_MOST: f32 = 18.0;
pub(crate) const HEADER_GAP: f32 = 8.0;
pub(crate) const HEADER_DOT: f32 = 6.0;
// The button for the rest of what a block has, alone at the header's right
// end as Warp's are (Matt, 2026-12-28): as tall as the header, its icon as
// large as the window's others, and so far in from the pane's edge. The
// words stop a gap short of it.
pub(crate) const HEADER_BUTTON: f32 = HEADER_HEIGHT;
pub(crate) const HEADER_BUTTON_ICON: f32 = ICON_SIZE;
pub(crate) const HEADER_BUTTON_INSET: f32 = 4.0;
pub(crate) const HEADER_MENU_ROOM: f32 = HEADER_BUTTON_INSET + HEADER_BUTTON + HEADER_GAP;
// What a terminal sends a shell for each.
pub(crate) const CTRL_C: u8 = 0x03;
pub(crate) const CTRL_D: u8 = 0x04;
pub(crate) const CTRL_L: u8 = 0x0c;
// The old Flux's input bar: what is between the output and the line over it,
// and between each of its two lines and what is typed.
pub(crate) const INPUT_BOX_GAP: f32 = 1.0;
pub(crate) const INPUT_BOX_PADDING: f32 = 8.0;
// The old Flux's strip at the window's foot: how tall it is, and the least
// it leaves the panes above it, short of which there is none. Then the
// room in from each of its ends and between two buttons, between a button
// and the strip's top and foot, inside each end of a button, its icon, the
// room between that and its words, and its corners.
pub(crate) const FOOT_HEIGHT: f32 = 46.0;
pub(crate) const FOOT_LEAST_ABOVE: f32 = 120.0;
pub(crate) const FOOT_PAD: f32 = 10.0;
pub(crate) const FOOT_GAP: f32 = 8.0;
pub(crate) const FOOT_INSET: f32 = 5.0;
pub(crate) const FOOT_CHIP_PAD: f32 = 10.0;
pub(crate) const FOOT_ICON: f32 = 13.0;
pub(crate) const FOOT_ICON_GAP: f32 = 6.0;
pub(crate) const FOOT_RADIUS: f32 = 5.0;
pub(crate) const FOOT_TEXT_SIZE: f32 = 13.0;
// What a press on each of its buttons does, said while the pointer is on it.
pub(crate) const FOOT_FOLDER_TIP: &str = "Change working directory";
pub(crate) const FOOT_BRANCH_TIP: &str = "Change git branch";
// The count of what is changed, on the strip and in a header, the old Flux's: `3 · +58 −9`, with
// a true minus sign, and `3+` where git listed more files than are read.
pub(crate) const CHANGED_THEN_LINES: &str = " \u{b7} ";
pub(crate) const CHANGED_ADDED: char = '+';
pub(crate) const CHANGED_REMOVED: char = '\u{2212}';
pub(crate) const CHANGED_AND_MORE: &str = "+";
// How strong a button's ground is, of the text's color, and under the
// pointer; and its edge, of its own color, which is whole under the pointer.
pub(crate) const FOOT_LIFT: f32 = 0.05;
pub(crate) const FOOT_HOVER_LIFT: f32 = 0.1;
pub(crate) const FOOT_EDGE: f32 = 0.8;
// The old Flux's, before the first row of what is typed; and how many columns
// that takes, which are blank before the others.
pub(crate) const PROMPT_MARK: char = '\u{276f}';
pub(crate) const PROMPT_COLUMNS: u16 = 2;
// The most rows a box shows of what is typed in it, where half the pane is
// no less (Matt, 2026-12-22).
pub(crate) const MOST_BOX_ROWS: usize = 10;
// The most edits of a line that can be undone, each of which keeps all it was.
pub(crate) const MOST_UNDONE: usize = 200;
// How far apart zsh has a line's tab stops.
pub(crate) const TAB_STOP: usize = 8;
// How many characters are asked the cells of at a time: each ask is a screen
// of one row, whose cost grows faster than its length, and whose columns are
// counted in a `u16`.
pub(crate) const CELLS_ASKED_AT_ONCE: usize = 1_000;
// What the old Flux put round a branch, as zsh's best known theme does.
pub(crate) const HEADER_BRANCH: [&str; 2] = ["git:(", ")"];
// And round how long a command took, as Warp does (Matt, 2026-12-28).
pub(crate) const HEADER_TIME: [&str; 2] = ["(", ")"];

// A pane's scroll bar: in the room a header's button leaves at the pane's
// edge, so neither is over the other. A thumb is never too short to see.
pub(crate) const SCROLL_BAR_WIDTH: f32 = 3.0;
pub(crate) const SCROLL_BAR_INSET: f32 = 1.0;
pub(crate) const SCROLL_BAR_LEAST: f32 = 16.0;

// The old Flux's, of its line over a command that did not fail.
pub(crate) const HEADER_LINE_ALPHA: f32 = 0.5;
// How a command's time is said.
pub(crate) const TENTH_OF_A_SECOND_MS: u128 = 100;
pub(crate) const SECOND: u64 = 1;
pub(crate) const MINUTE: u64 = 60 * SECOND;
pub(crate) const HOUR: u64 = 60 * MINUTE;
pub(crate) const DAY: u64 = 24 * HOUR;
// The old Flux's: a row 46 points tall for a name over a dim line, its
// highlight a point short of it at the top and at the foot.
pub(crate) const ROW_HEIGHT: f32 = 44.0;
pub(crate) const ROW_GAP: f32 = 2.0;
// The old Flux's dim line, and what it put between its two parts; and the
// share of it a command is never cut under for a long branch.
pub(crate) const SECOND_TEXT_SIZE: f32 = 11.5;
pub(crate) const SECOND_LINE_BETWEEN: &str = " \u{b7} ";
pub(crate) const COMMAND_SHARE: f32 = 1.0 / 3.0;
// The icon before a row's branch, and the room after it.
pub(crate) const BRANCH_ICON: f32 = 11.0;
pub(crate) const BRANCH_ICON_GAP: f32 = 3.0;
// The buttons that float over the row under the pointer, at its top right
// corner: one's side, its icon, the room round them all, how far inside the
// row's corner they are, and their box's corners.
pub(crate) const ROW_BUTTON: f32 = 20.0;
pub(crate) const ROW_BUTTON_ICON: f32 = 12.0;
pub(crate) const ROW_BUTTONS_PAD: f32 = 1.0;
pub(crate) const ROW_BUTTONS_INSET: f32 = 3.0;
pub(crate) const ROW_BUTTONS_RADIUS: f32 = 6.0;
// The card beside the row under the pointer: how far from the sidebar's edge
// it is, the least and the most it is wide, the room inside its edge, a
// line's height, an icon and the room after it, the room before the count at
// its last line's end, and its sizes of text.
pub(crate) const TAB_CARD_AWAY: f32 = 6.0;
pub(crate) const TAB_CARD_WIDTHS: (f32, f32) = (180.0, 380.0);
pub(crate) const TAB_CARD_PADDING: f32 = 12.0;
pub(crate) const TAB_CARD_ROW: f32 = 22.0;
pub(crate) const TAB_CARD_ICON: f32 = 12.0;
pub(crate) const TAB_CARD_ICON_GAP: f32 = 5.0;
pub(crate) const TAB_CARD_COUNT_GAP: f32 = 16.0;
pub(crate) const TAB_CARD_TEXT_SIZE: f32 = 13.0;
pub(crate) const TAB_CARD_TYPED_SIZE: f32 = 12.0;
pub(crate) const TAB_CARD_DIM_SIZE: f32 = 11.5;
// What a tab that holds a shell is.
pub(crate) const TAB_IS_A_SHELL: &str = "Terminal";
// The old Flux's dot on the corner of a tab's icon: how wide it is, how
// far past that corner it reaches, and the ring round it.
pub(crate) const DOT: f32 = 8.0;
pub(crate) const DOT_REACH: f32 = 3.0;
pub(crate) const DOT_RING: f32 = 2.0;
pub(crate) const DOT_LINE: f32 = 1.5;
// The old Flux's: its rows' inset and padding, and its interface text.
// The old Flux's bar along the foot of a working tab's row: how thick, how
// far above the row's foot, and how faint the line it fills. One that
// slides is a round head with a tail behind it that thins and fades, in so
// many pieces; the tail is this share of the bar's length, and the head
// crosses in this long.
pub(crate) const BAR_THICK: f32 = 2.0;
pub(crate) const BAR_LIFT: f32 = 3.0;
pub(crate) const BAR_TRACK_ALPHA: f32 = 0.18;
pub(crate) const BAR_HEAD: f32 = 4.0;
pub(crate) const BAR_TAIL: f32 = 0.35;
pub(crate) const BAR_TAIL_THIN: f32 = 1.0;
pub(crate) const BAR_TAIL_PIECES: u8 = 14;
pub(crate) const BAR_CROSSING: Duration = Duration::from_millis(1400);

pub(crate) const ROW_INSET: f32 = 6.0;
// The corners of the mark behind the tab in front, and the row pointed at.
pub(crate) const ROW_RADIUS: f32 = 7.0;
pub(crate) const ROW_PADDING: f32 = 10.0;
// The old Flux's: between a row's icon and its title.
pub(crate) const ROW_ICON_GAP: f32 = 10.0;
// The old Flux's rail: an icon with a row's inset and padding on
// each side of it, so each icon is where the full panel has it.
pub(crate) const RAIL_WIDTH: f32 = 2.0 * (ROW_INSET + ROW_PADDING) + ICON_SIZE;
// The old Flux's: how long a rail takes to open or close, how often
// it is drawn on the way, and how far open it is before its words
// are worth drawing.
pub(crate) const RAIL_TRAVEL: Duration = Duration::from_millis(170);
pub(crate) const RAIL_FRAME: Duration = Duration::from_millis(16);
pub(crate) const WORDS_SHOW_FROM: f32 = 0.05;
pub(crate) const TEXT_SIZE: f32 = 13.0;
// The old Flux's menu, all of it: a row's height, the room inside the card's
// edge and inside each end of a row, a row's icon, the room after it and
// between a name and what it is, the least it is wide, and its corners and a
// mark's.
pub(crate) const MENU_ROW_HEIGHT: f32 = 25.0;
pub(crate) const MENU_PADDING: f32 = 5.0;
pub(crate) const MENU_ROW_PADDING: f32 = 8.0;
pub(crate) const MENU_ICON: f32 = 14.0;
pub(crate) const MENU_ICON_GAP: f32 = 8.0;
pub(crate) const MENU_LABEL_GAP: f32 = 12.0;
pub(crate) const MENU_LEAST_WIDTH: f32 = 160.0;
pub(crate) const MENU_RADIUS: f32 = 10.0;
pub(crate) const MENU_ROW_RADIUS: f32 = 7.0;
// The bar that says where the rows in view are among them all: how wide, how
// far in from the card's edge, and the least it is tall.
pub(crate) const MENU_BAR_WIDTH: f32 = 3.0;
pub(crate) const MENU_BAR_INSET: f32 = 1.0;
pub(crate) const MENU_BAR_LEAST: f32 = 12.0;
// The old Flux's card beside the menu, that says more of the row chosen: how
// far from the menu, how wide where there is room and the least it is shown
// at, the room inside its edge and between its name and what is under it, the
// most lines its name is given, a line's height under that, and that text's
// size.
pub(crate) const DETAIL_AWAY: f32 = 6.0;
pub(crate) const DETAIL_WIDTH: f32 = 300.0;
pub(crate) const DETAIL_LEAST_WIDTH: f32 = 150.0;
pub(crate) const DETAIL_PADDING: f32 = 12.0;
pub(crate) const DETAIL_GAP: f32 = 4.0;
pub(crate) const DETAIL_NAME_LINES: usize = 3;
pub(crate) const DETAIL_FACT_ROW: f32 = 22.0;
pub(crate) const DETAIL_TEXT_SIZE: f32 = 11.5;
// A name is broken after one where it can be, so no folder's is split.
pub(crate) const PATH_SLASH: char = '/';
// The most cells a name is given, and the fewest it keeps before what the row
// says is dropped to make room.
pub(crate) const MENU_MOST_NAME: usize = 48;
pub(crate) const MENU_LEAST_NAME: usize = 8;
// The most rows in view, and so many over what it is for keep it there,
// whatever room there is below.
pub(crate) const MENU_MOST_ROWS: usize = 12;
pub(crate) const MENU_ROWS_ENOUGH: usize = 4;
// The old Flux's, of a menu with a title: the most rows in view, and the fewest
// cells of a name that leave room for what is at the right.
pub(crate) const TITLED_MOST_ROWS: usize = 9;
pub(crate) const TITLED_LEAST_NAME: usize = 16;
// Those over its rows and under them.
pub(crate) const TITLED_LINES: usize = 2;
// What lies over the whole window: how dark what is under it goes, the old
// Flux's; how wide the room of a list of things to do is, its card being that
// less a card's margins; and how far under the title bar that starts.
pub(crate) const SCRIM: Color = Color::new(0.0, 0.0, 0.0, 0.45);
pub(crate) const OVER_WIDTH: f32 = 568.0;
pub(crate) const OVER_TOP: f32 = 16.0;
// Of a list of things to do: the keys under its rows, and what its field says
// while nothing is typed.
pub(crate) const CHOICES_KEYS: &str =
    "\u{2191} \u{2193} to navigate    enter to run    esc to dismiss";
// Of a list whose rows are seen in the window under it.
pub(crate) const PREVIEW_KEYS: &str =
    "\u{2191} \u{2193} to preview    enter to keep    esc to put back";
pub(crate) const CHOICES_PLACEHOLDER: &str = "type to search";
// A list that is searched is as wide as its control, and no narrower than
// this: room for a font's name beside its field's count.
pub(crate) const SEARCHED_WIDTH: f32 = 320.0;
// The most a thing's menu is: a branch too long to say in that is not said.
// And the room between two parts of its rows, with a line in its middle.
pub(crate) const OF_A_THING_MOST: f32 = 360.0;
pub(crate) const MENU_PART_GAP: f32 = 9.0;
// The sheet of keys: the room inside its edge, its title's line and size, a
// line's height, the least a column is wide, the room between a row's words
// and its keys and between two columns, and the most columns it is laid in.
pub(crate) const SHEET_PADDING: f32 = 18.0;
pub(crate) const SHEET_TITLE_ROW: f32 = 30.0;
pub(crate) const SHEET_TITLE_SIZE: f32 = 15.0;
pub(crate) const SHEET_ROW: f32 = 20.0;
pub(crate) const SHEET_LEAST_COLUMN: f32 = 240.0;
pub(crate) const SHEET_KEYS_GAP: f32 = 24.0;
pub(crate) const SHEET_COLUMN_GAP: f32 = 36.0;
pub(crate) const SHEET_MOST_COLUMNS: usize = 4;
pub(crate) const SHEET_TITLE: &str = "Keyboard shortcuts";
// Where an action has no key.
pub(crate) const SHEET_NO_KEY: &str = "\u{2014}";
pub(crate) const SHEET_ENDS: &str = "Esc closes";
// After the palette's keys.
pub(crate) const SHEET_RUNS_BY_NAME: &str = " runs any of these by name";
// The keys of a pane's box, which are in no keymap: they are listed so the
// sheet says all the keys there are.
pub(crate) const SHEET_BOX_HEADING: &str = "Input box";
pub(crate) const SHEET_BOX_KEYS: [(&str, &str); 7] = [
    ("Run command", "Enter"),
    ("New line", "Shift+Enter"),
    ("Complete a word", "Tab"),
    ("Previous / next command", "Up / Down"),
    ("Search history", "Ctrl+R"),
    ("Close a menu or a search", "Esc"),
    ("Select text in a full-screen app", "Shift+drag"),
];
// The first eight of the sixteen have a bright one each, this many
// after it.
pub(crate) const BRIGHT_AFTER: u8 = 8;
// How much of its own color dim text keeps: the rest is what it
// stands on. The old Flux's, and Alacritty's 0.66, which goes
// toward black where this goes toward the background, so dim text
// is fainter on a light theme too.
pub(crate) const DIM_STRENGTH: f32 = 0.66;
// The old Flux's settings page (`ui/page.rs`): the list of sections down
// its left, no wider than this share of a narrow page, with the room
// inside it, a name's row, the room over the first and between two, and
// under the line at its foot.
pub(crate) const PAGE_NAV_WIDTH: f32 = 176.0;
pub(crate) const PAGE_NAV_SHARE: f32 = 0.4;
pub(crate) const PAGE_NAV_PAD: f32 = 10.0;
pub(crate) const PAGE_NAV_ROW: f32 = 30.0;
pub(crate) const PAGE_NAV_TOP: f32 = 18.0;
pub(crate) const PAGE_NAV_GAP: f32 = 2.0;
pub(crate) const PAGE_FOOT_BOTTOM: f32 = 14.0;
pub(crate) const PAGE_NO_FILE: &str = "No settings file";
// What its tab's row says.
pub(crate) const PAGE_NAME: &str = "Settings";
// Then the rows' column: the room either side of it, the most it is wide,
// its heading with the room over and under it, a row with the room inside
// each end of its mark and between two, and between a row's words and its
// control.
pub(crate) const PAGE_PAD: f32 = 30.0;
pub(crate) const PAGE_MOST_WIDTH: f32 = 680.0;
pub(crate) const PAGE_HEADING_SIZE: f32 = 20.0;
pub(crate) const PAGE_HEADING_TOP: f32 = 26.0;
pub(crate) const PAGE_HEADING_GAP: f32 = 18.0;
pub(crate) const PAGE_ROW: f32 = 56.0;
pub(crate) const PAGE_ROW_PAD: f32 = 12.0;
pub(crate) const PAGE_ROW_GAP: f32 = 4.0;
pub(crate) const PAGE_CONTROL_GAP: f32 = 16.0;
pub(crate) const PAGE_RADIUS: f32 = 7.0;
// The line round the row the keys are on, and round a field typed in.
pub(crate) const FOCUS_RING: f32 = 1.5;
// The old Flux's controls (`ui/kit/controls.rs`): the height all but the
// toggle share; the toggle, with the room round its knob; a stepper's
// buttons, the number between them and their marks; and a field, with the
// room inside each end of it.
pub(crate) const CONTROL_HEIGHT: f32 = 26.0;
pub(crate) const TOGGLE_WIDTH: f32 = 40.0;
pub(crate) const TOGGLE_HEIGHT: f32 = 22.0;
pub(crate) const TOGGLE_INSET: f32 = 3.0;
pub(crate) const TOGGLE_KNOB: Color = Color::new(1.0, 1.0, 1.0, 1.0);
pub(crate) const STEPPER_BUTTON: f32 = 26.0;
pub(crate) const STEPPER_VALUE: f32 = 88.0;
pub(crate) const STEPPER_MARK_SIZE: f32 = 15.0;
pub(crate) const STEPPER_LESS: &str = "\u{2212}";
pub(crate) const STEPPER_MORE: &str = "+";
pub(crate) const PAGE_FIELD_PAD: f32 = 9.0;
// A color's row, the old Flux's: the box of its code, and the color
// itself in a square at the box's left.
pub(crate) const PAGE_CODE_WIDTH: f32 = 96.0;
pub(crate) const SWATCH: f32 = 22.0;
pub(crate) const SWATCH_RADIUS: f32 = 5.0;
pub(crate) const SWATCH_GAP: f32 = 10.0;
// The box of a control that opens a list: wide enough for the title of a
// copy of a theme, "Tokyo Night Storm (custom)".
pub(crate) const PAGE_CHOICE_WIDTH: f32 = 230.0;
// The mark, at the right of a control that opens a list.
pub(crate) const CHOICE_MARK: f32 = 14.0;
