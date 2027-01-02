use flux_file::Format;

pub const DEFAULT_THEME: &str = "tokyo-night-storm";

// The sixteen terminal colors a light theme borrows when it does not
// set its own; a dark one borrows the default theme's.
pub(crate) const LIGHT_STOCK: &str = "catppuccin-latte";

// Built into Flux, in the order a list shows them. A built-in name
// always means the built-in theme: a person's file of that name is not
// used, so "Tokyo Night" means the same thing everywhere.
pub(crate) const BUILT_IN: [(&str, &str); 34] = [
    (
        "tokyo-night-storm",
        include_str!("../themes/tokyo-night-storm.toml"),
    ),
    ("tokyo-night", include_str!("../themes/tokyo-night.toml")),
    (
        "tokyo-night-day",
        include_str!("../themes/tokyo-night-day.toml"),
    ),
    (
        "tokyo-night-neon",
        include_str!("../themes/tokyo-night-neon.toml"),
    ),
    (
        "catppuccin-mocha",
        include_str!("../themes/catppuccin-mocha.toml"),
    ),
    (
        "catppuccin-macchiato",
        include_str!("../themes/catppuccin-macchiato.toml"),
    ),
    (
        "catppuccin-frappe",
        include_str!("../themes/catppuccin-frappe.toml"),
    ),
    (
        "catppuccin-latte",
        include_str!("../themes/catppuccin-latte.toml"),
    ),
    ("gruvbox-dark", include_str!("../themes/gruvbox-dark.toml")),
    ("nord", include_str!("../themes/nord.toml")),
    ("dracula", include_str!("../themes/dracula.toml")),
    ("rose-pine", include_str!("../themes/rose-pine.toml")),
    (
        "everforest-dark",
        include_str!("../themes/everforest-dark.toml"),
    ),
    ("kanagawa", include_str!("../themes/kanagawa.toml")),
    (
        "solarized-dark",
        include_str!("../themes/solarized-dark.toml"),
    ),
    (
        "solarized-light",
        include_str!("../themes/solarized-light.toml"),
    ),
    ("one-dark", include_str!("../themes/one-dark.toml")),
    ("ayu-mirage", include_str!("../themes/ayu-mirage.toml")),
    ("harbor", include_str!("../themes/harbor.toml")),
    ("lagoon", include_str!("../themes/lagoon.toml")),
    ("outatime", include_str!("../themes/outatime.toml")),
    ("miami", include_str!("../themes/miami.toml")),
    ("miami-sunset", include_str!("../themes/miami-sunset.toml")),
    ("hoverboard", include_str!("../themes/hoverboard.toml")),
    (
        "hoverboard-bright",
        include_str!("../themes/hoverboard-bright.toml"),
    ),
    ("stardate", include_str!("../themes/stardate.toml")),
    (
        "obsidian-order",
        include_str!("../themes/obsidian-order.toml"),
    ),
    ("mako-soldier", include_str!("../themes/mako-soldier.toml")),
    ("grand-line", include_str!("../themes/grand-line.toml")),
    ("bebop", include_str!("../themes/bebop.toml")),
    ("matrix", include_str!("../themes/matrix.toml")),
    (
        "command-prompt",
        include_str!("../themes/command-prompt.toml"),
    ),
    ("powershell", include_str!("../themes/powershell.toml")),
    ("aubergine", include_str!("../themes/aubergine.toml")),
];

// The keys at the top of a theme file. `ui` is the table of Flux's own
// colors.
pub(crate) const NAME: &str = "name";
pub(crate) const BACKGROUND: &str = "background";
pub(crate) const FOREGROUND: &str = "foreground";
pub(crate) const CURSOR: &str = "cursor";
pub(crate) const BLOCK_HEADER: &str = "block_header";
pub(crate) const UI: &str = "ui";
// Two colors have the key `cursor`: this is what a person reads for the
// one under `[ui]`, in Flux's own fields. The old Flux's.
pub(crate) const INPUT_CURSOR: &str = "Input cursor";

// A copy made of a built-in theme, for a color set in it: what follows
// the theme's name in the copy's, and its title in the copy's. The old
// Flux's. A second copy is `-custom-2`, and so on for this many.
pub(crate) const COPY_NAME: &str = "-custom";
pub(crate) const COPY_TITLE: &str = " (custom)";
pub(crate) const COPY_TRIES: usize = 8;

// The sixteen numbered colors, in order, as a theme file names them.
pub(crate) const ANSI_KEYS: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "bright_white",
];
pub(crate) const RED: usize = 1;
pub(crate) const GREEN: usize = 2;
pub(crate) const YELLOW: usize = 3;
pub(crate) const BLUE: usize = 4;
pub(crate) const MAGENTA: usize = 5;
pub(crate) const CYAN: usize = 6;

// A `[ui]` color a theme leaves out takes another it does set: a theme
// that sets only `divider` gets its input box's rules in that color too.
// (left out, the one it takes)
pub(crate) const FOLLOWS: [(&str, &str); 4] = [
    ("input_rule", "divider"),
    ("input_prompt", "accent"),
    ("popup_selected_text", "input_text"),
    ("tab_focused_dim", "tab_focused_text"),
];

// The most characters of text from a theme file that are shown: its
// title, a key, a color.
pub(crate) const TITLE_CHARS: usize = 40;
pub(crate) const NAME_CHARS: usize = 30;
pub(crate) const THEME_EXTENSION: &str = "toml";
// A theme file's format: at version 1, the old Flux's, with no
// migration yet. A real theme file is two or three kilobytes.
pub(crate) const FORMAT: Format = Format {
    migrations: &[],
    max_bytes: 256 * 1024,
};
pub(crate) const KEY_CHARS: usize = 40;
pub(crate) const COLOR_CHARS: usize = 20;

// How Flux works out what a theme leaves out, from the theme's own
// colors. A share is how much of the second color is mixed into the
// first; an alpha is how opaque a tint is laid over what is under it.
pub(crate) const BLOCK_HEADER_SHARE: f32 = 0.08;
pub(crate) const BLOCK_FAILED_SHARE: f32 = 0.22;
pub(crate) const SIDEBAR_DEPTH: f32 = 0.28;
pub(crate) const POPUP_DEPTH: f32 = 0.18;
pub(crate) const FOCUSED_TAB_SHARE: f32 = 0.10;
pub(crate) const NOTICE_SHARE: f32 = 0.18;
pub(crate) const STICKY_SHARE: f32 = 0.10;
pub(crate) const STICKY_ALPHA: f32 = 0.96;
pub(crate) const STICKY_FAILED_SHARE: f32 = 0.22;
pub(crate) const DIVIDER_SHARE: f32 = 0.22;
pub(crate) const TAB_TEXT_SHARE: f32 = 0.60;
pub(crate) const INPUT_DIM_SHARE: f32 = 0.45;
pub(crate) const POPUP_SELECTED_SHARE: f32 = 0.20;
pub(crate) const SELECTION_ALPHA: f32 = 0.30;
pub(crate) const BLOCK_SELECTED_ALPHA: f32 = 0.20;
pub(crate) const SEARCH_MATCH_ALPHA: f32 = 0.35;
pub(crate) const SEARCH_FOCUS_ALPHA: f32 = 0.70;
pub(crate) const SCROLLBAR_THUMB_ALPHA: f32 = 0.45;
pub(crate) const SCROLLBAR_TRACK_ALPHA: f32 = 0.10;
pub(crate) const PANE_ACCENT_ALPHA: f32 = 0.9;

// Text is held to a least contrast against what it sits on (WCAG's
// ratio, 1 to 21): a palette whose own text or accent is soft would
// otherwise give chrome too faint to read. Dim text may be fainter
// than plain text.
pub(crate) const DIM_CONTRAST: f32 = 3.0;
pub(crate) const PLAIN_CONTRAST: f32 = 4.5;

// A surface made a shade off the background must differ from it by this
// much to be seen as a surface of its own.
pub(crate) const SEEN_APART: f32 = 1.06;
// A light background darkens less for the same depth: a light sidebar
// at the full depth looks dirty.
pub(crate) const LIGHT_DEPTH: f32 = 0.3;
// The steps a color takes toward black or white until it can be read,
// or seen, and how far one step lightens.
pub(crate) const STEPS: i32 = 20;
pub(crate) const LIGHTEN_STEP: f32 = 0.01;

// Relative luminance, as sRGB and WCAG measure it.
pub(crate) const LUMA_RED: f32 = 0.2126;
pub(crate) const LUMA_GREEN: f32 = 0.7152;
pub(crate) const LUMA_BLUE: f32 = 0.0722;
pub(crate) const LIGHT_LUMA: f32 = 0.5;
pub(crate) const LINEAR_BELOW: f32 = 0.04045;
pub(crate) const LINEAR_SLOPE: f32 = 12.92;
pub(crate) const GAMMA_OFFSET: f32 = 0.055;
pub(crate) const GAMMA: f32 = 2.4;
pub(crate) const FLARE: f32 = 0.05;
