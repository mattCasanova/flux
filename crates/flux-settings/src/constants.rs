use flux_config::UiWeight;

use crate::color;
use crate::setting::{Section, Setting};

// The old Flux's sections and rows, for every setting the new Flux uses.
// The file has a padding for each way, so the page has a row for each.
pub const SECTIONS: &[Section] = &[
    Section {
        name: "Appearance",
        rows: &[
            Setting::TextSize,
            Setting::Font,
            Setting::AllFonts,
            Setting::LineHeight,
            Setting::Bold,
            Setting::Italic,
            Setting::PaddingAcross,
            Setting::PaddingDown,
            Setting::BoldIsBright,
            Setting::InputColor,
            Setting::CompletionHidden,
            Setting::CursorUnderline,
            Setting::CursorBlink,
        ],
    },
    Section {
        name: "Theme and colors",
        rows: &color::ROWS,
    },
    Section {
        name: "Sidebar",
        rows: &[
            Setting::SidebarShown,
            Setting::SidebarRail,
            Setting::SidebarWidth,
            Setting::SidebarAnimate,
        ],
    },
    Section {
        name: "Footer",
        rows: &[Setting::FooterShown, Setting::FooterMuted],
    },
    Section {
        name: "Session",
        rows: &[
            Setting::RestoreTabs,
            Setting::Scrollback,
            Setting::ProgramsCopy,
        ],
    },
    // First in its section, and alone there in the old Flux: the page
    // changes size under the pointer, and no row is over it for the next
    // press to land on.
    Section {
        name: "Interface",
        rows: &[
            Setting::InterfaceSize,
            Setting::InterfaceFont,
            Setting::InterfaceWeight,
        ],
    },
];

pub(crate) const TEXT_SIZE: &str = "Text size";
pub(crate) const TEXT_SIZE_DETAIL: &str = "Terminal text, in points";
pub(crate) const FONT: &str = "Font";
pub(crate) const FONT_DETAIL: &str = "A monospace font, for the terminal's text";
pub(crate) const ALL_FONTS: &str = "List all fonts";
pub(crate) const ALL_FONTS_DETAIL: &str = "Offer every font above, not only monospace ones";
pub(crate) const LINE_HEIGHT: &str = "Line height";
pub(crate) const LINE_HEIGHT_DETAIL: &str = "Row height as a multiple of the text size";
pub(crate) const BOLD: &str = "Bold";
pub(crate) const BOLD_DETAIL: &str = "Draw all of the terminal's text bold";
pub(crate) const ITALIC: &str = "Italic";
pub(crate) const ITALIC_DETAIL: &str = "Draw all of the terminal's text slanted";
pub(crate) const PADDING_ACROSS: &str = "Padding across";
pub(crate) const PADDING_ACROSS_DETAIL: &str = "Space left and right of the text, in points";
pub(crate) const PADDING_DOWN: &str = "Padding down";
pub(crate) const PADDING_DOWN_DETAIL: &str = "Space above and below the text, in points";
pub(crate) const BOLD_IS_BRIGHT: &str = "Bright bold text";
pub(crate) const BOLD_IS_BRIGHT_DETAIL: &str =
    "Draw bold text in the bright variant of its color, as iTerm does";
pub(crate) const INPUT_COLOR: &str = "Color the command line";
pub(crate) const INPUT_COLOR_DETAIL: &str =
    "As you type: green for a command that exists, red for one that does not";
pub(crate) const COMPLETION_HIDDEN: &str = "Complete hidden names";
pub(crate) const COMPLETION_HIDDEN_DETAIL: &str =
    "Tab offers names that start with a dot; off, only once you type the dot";
pub(crate) const CURSOR_UNDERLINE: &str = "Underline cursor";
pub(crate) const CURSOR_UNDERLINE_DETAIL: &str =
    "A bar under the character; off is a block over it";
pub(crate) const CURSOR_BLINK: &str = "Blinking cursor";
pub(crate) const CURSOR_BLINK_DETAIL: &str = "On and off about once a second";
// The old Flux's name. Its detail said "Starts with the next launch":
// here a window stops keeping its tabs, or starts, at once.
pub(crate) const RESTORE_TABS: &str = "Restore tabs";
pub(crate) const RESTORE_TABS_DETAIL: &str =
    "Reopen tabs and splits at launch, each in its folder. Off, none are kept";
pub(crate) const PROGRAMS_COPY: &str = "Programs may copy";
pub(crate) const PROGRAMS_COPY_DETAIL: &str =
    "A program in a pane may put text on the clipboard. None may read it";
pub(crate) const THEME: &str = "Theme";
pub(crate) const THEME_DETAIL: &str = "The colors of the terminal and of Flux's own screens";
// The old Flux's words.
pub(crate) const NOT_A_COLOR: &str = "a color is # and six or eight hex digits, like #7aa2f7";
pub(crate) const SIDEBAR_SHOWN: &str = "Show sidebar";
pub(crate) const SIDEBAR_SHOWN_DETAIL: &str = "The list of tabs down the left";
pub(crate) const SIDEBAR_RAIL: &str = "Icons only";
pub(crate) const SIDEBAR_RAIL_DETAIL: &str =
    "A rail of icons that opens over the panes under the pointer";
pub(crate) const SIDEBAR_WIDTH: &str = "Sidebar width";
pub(crate) const SIDEBAR_WIDTH_DETAIL: &str = "Of the full panel, in points";
pub(crate) const FOOTER_SHOWN: &str = "Show footer";
pub(crate) const FOOTER_SHOWN_DETAIL: &str = "The folder, branch and changes under the panes";
pub(crate) const FOOTER_MUTED: &str = "Muted footer";
pub(crate) const FOOTER_MUTED_DETAIL: &str = "Gray buttons, with only the lines changed in color";
pub(crate) const SIDEBAR_ANIMATE: &str = "Slide open";
pub(crate) const SIDEBAR_ANIMATE_DETAIL: &str = "Off makes the rail jump open and closed";
pub(crate) const SCROLLBACK: &str = "Scrollback";
pub(crate) const SCROLLBACK_DETAIL: &str = "Lines kept per pane. Applies to new tabs and splits";
pub(crate) const INTERFACE_SIZE: &str = "Interface text size";
pub(crate) const INTERFACE_SIZE_DETAIL: &str =
    "The sidebar, menus and this page, in points. The page moves as it changes";
pub(crate) const INTERFACE_FONT: &str = "Interface font";
pub(crate) const INTERFACE_FONT_DETAIL: &str = "For the sidebar, menus and this page";
// What the list says for no name at all.
pub(crate) const SYSTEM_FONT: &str = "System";
pub(crate) const INTERFACE_WEIGHT: &str = "Interface text weight";
pub(crate) const INTERFACE_WEIGHT_DETAIL: &str = "How heavy the sidebar, menus and this page are";
// Lightest first: less is the one before and more the one after.
pub(crate) const WEIGHTS: [UiWeight; 3] = [UiWeight::Normal, UiWeight::Semibold, UiWeight::Bold];
pub(crate) const WEIGHT_NORMAL: &str = "Normal";
pub(crate) const WEIGHT_SEMIBOLD: &str = "Semibold";
pub(crate) const WEIGHT_BOLD: &str = "Bold";

// Where a number's less and more stop, and how far one press moves it:
// the old Flux's. A typed number may go as far as the file takes.
pub(crate) const TEXT_SIZE_BUTTONS: Buttons = Buttons::new(6.0, 48.0, 1.0);
// Its buttons stop where the file does.
pub(crate) const LINE_HEIGHT_STEP: f32 = 0.05;
pub(crate) const PADDING_BUTTONS: Buttons = Buttons::new(0.0, 64.0, 2.0);
pub(crate) const SIDEBAR_WIDTH_BUTTONS: Buttons = Buttons::new(120.0, 480.0, 10.0);
pub(crate) const SCROLLBACK_BUTTONS: Buttons = Buttons::new(1_000.0, 1_000_000.0, 1_000.0);
pub(crate) const INTERFACE_SIZE_BUTTONS: Buttons = Buttons::new(10.0, 20.0, 1.0);

// Finer than any step, and it keeps 1.2500001 off the page and out of
// the file.
pub(crate) const DECIMALS_KEPT: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Buttons {
    pub(crate) least: f32,
    pub(crate) most: f32,
    pub(crate) by: f32,
}

impl Buttons {
    pub(crate) const fn new(least: f32, most: f32, by: f32) -> Self {
        Self { least, most, by }
    }
}
