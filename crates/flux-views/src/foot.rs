use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Outline, Text};
use flux_font::{Face, Font, Slant, Weight};
use flux_math::{Point, Rect};
use flux_mux::Tab;
use flux_paneframe::{Changed, HiddenBytes};
use flux_theme::Theme;

use crate::changed::{self, Tone};
use crate::constants::{
    FOOT_BRANCH_TIP, FOOT_CHIP_PAD, FOOT_EDGE, FOOT_FOLDER_TIP, FOOT_GAP, FOOT_HOVER_LIFT,
    FOOT_ICON, FOOT_ICON_GAP, FOOT_INSET, FOOT_LIFT, FOOT_PAD, FOOT_RADIUS, FOOT_TEXT_SIZE, LINE,
};
use crate::fit;
use crate::hit::{FootHit, Hit};
use crate::one_line::{as_a_line, folder_said};
use crate::tooltip::{Tells, Tooltip};
use crate::view::{Context, View};

// The terminal's own font, as the old Flux's strip had: what it says is
// what a shell says.
const FONT: Font = Font {
    face: Face::Mono,
    size: FOOT_TEXT_SIZE,
    weight: Weight::Regular,
    slant: Slant::Upright,
};

// All of a chip but its words.
const AROUND_THE_WORDS: f32 = FOOT_CHIP_PAD * 2.0 + FOOT_ICON + FOOT_ICON_GAP;

// What the strip says of a pane: where its shell is, and the branch
// there, and how much is changed in its repository. Plain values, worked
// out by whoever keeps the shells at each draw.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FootSays {
    // Named from the root.
    pub folder: Option<HiddenBytes>,
    pub branch: Option<HiddenBytes>,
    // None where it is in no repository, or git has not said yet.
    pub changes: Option<Changed>,
}

// Whether the strip is there, as whoever keeps the settings and the shells
// says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootIs {
    // The settings ask for none.
    Off,
    // Asked for, and away while the program in focus has the whole screen:
    // the panes have its room.
    Away,
    Shown(FootLook),
}

// How the strip's buttons are drawn, which is a setting (Matt, 2026-12-28).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FootLook {
    // In the theme's own color for them.
    #[default]
    Colorful,
    // In the sidebar's gray, with the thin rule's for their edge. What was
    // added and removed keep their colors in both.
    Muted,
}

// The old Flux's strip of buttons at the window's foot, which is its
// bounds: the folder of the pane in focus and its branch, so a box need
// say neither. A shell that has not said its folder has no button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FootStrip {
    pub(crate) look: FootLook,
}

#[derive(Clone, Debug, PartialEq)]
struct Chip {
    part: FootHit,
    // Drawn one after the other, each in its color.
    words: Vec<(Tone, String)>,
    at: Rect,
}

fn plain(words: String) -> Vec<(Tone, String)> {
    vec![(Tone::Own, words)]
}

// Where the strip is short, the folder is cut to its last name, then the
// branch is cut and left off, then the rest of the folder: the old Flux's
// order. The count is whole or left off, as half a number is another
// number: it is kept while it fits beside the folder's last name.
fn chips(bounds: Rect, context: Context<'_>) -> Vec<Chip> {
    let Some(pane) = context.tabs.current_tab().map(Tab::focus) else {
        return Vec::new();
    };
    let says = context.frames.foot(pane);
    let Some(folder) = &says.folder else {
        return Vec::new();
    };
    let folder = folder_said(folder, context.home);
    let measure = context.text;
    let wide = |words: &str| AROUND_THE_WORDS + measure.width(words, FONT);
    let room = bounds.size.width - FOOT_PAD * 2.0;
    let least = wide(&fit::last_name(&folder)) + FOOT_GAP;
    let wide_of = |words: &[(Tone, String)]| {
        let widths = words.iter().map(|(_, words)| measure.width(words, FONT));
        AROUND_THE_WORDS + widths.sum::<f32>()
    };
    let changes = says.changes.and_then(changed::said);
    let changes = changes.filter(|changes| least + wide_of(changes) <= room);
    let room = room
        - changes
            .as_deref()
            .map_or(0.0, |changes| wide_of(changes) + FOOT_GAP);
    let branch = says.branch.as_ref().and_then(|branch| {
        let left = room - least - AROUND_THE_WORDS;
        fit::cut_between(&as_a_line(branch), ["", ""], FONT, left, measure)
    });
    let taken = branch
        .as_ref()
        .map_or(0.0, |branch| wide(branch) + FOOT_GAP);
    let folder = fit::cut_path(&folder, FONT, room - taken - AROUND_THE_WORDS, measure);
    let mut left = bounds.origin.x + FOOT_PAD;
    let said = [
        (FootHit::Folder, folder.map(plain)),
        (FootHit::Branch, branch.map(plain)),
        (FootHit::Changes, changes),
    ];
    let chips = said.into_iter().filter_map(|(part, words)| {
        let words = words?;
        let at = Rect::new(
            left,
            bounds.origin.y + FOOT_INSET,
            wide_of(&words),
            bounds.size.height - FOOT_INSET * 2.0,
        );
        left = at.right() + FOOT_GAP;
        Some(Chip { part, words, at })
    });
    chips.collect()
}

// A button's words are in the strip's one color (Matt, 2026-12-28), which
// is the theme's to say, and what was added and removed in their own.
fn tone_of(tone: Tone, own: Color, theme: &Theme) -> Color {
    match tone {
        Tone::Own => own,
        Tone::Added | Tone::Removed => changed::color_of(tone, theme),
    }
}

const fn icon_of(part: FootHit) -> Icon {
    match part {
        FootHit::Folder | FootHit::Ground => Icon::Folder,
        FootHit::Branch => Icon::GitBranch,
        FootHit::Changes => Icon::File,
    }
}

// The count says and does nothing more at a press, so it is not lit as a
// button is.
const fn is_a_button(part: FootHit) -> bool {
    match part {
        FootHit::Folder | FootHit::Branch => true,
        FootHit::Changes | FootHit::Ground => false,
    }
}

// What a press on a button does, for the box over it.
const fn tip_of(part: FootHit) -> Option<&'static str> {
    match part {
        FootHit::Folder => Some(FOOT_FOLDER_TIP),
        FootHit::Branch => Some(FOOT_BRANCH_TIP),
        FootHit::Changes | FootHit::Ground => None,
    }
}

// Of the button under the pointer, which says what a press on it does:
// its words alone do not.
pub(crate) fn tooltip(bounds: Rect, context: Context<'_>) -> Option<Tooltip> {
    let pointer = context.pointer?;
    let chips = chips(bounds, context);
    let chip = chips.into_iter().find(|chip| chip.at.contains(pointer))?;
    Some(Tooltip {
        tells: Tells::Words(tip_of(chip.part)?),
        anchor: chip.at,
    })
}

fn middle(of: Rect, tall: f32) -> f32 {
    of.origin.y + (of.size.height - tall) / 2.0
}

impl View for FootStrip {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let theme = context.theme;
        // The main area's ground ends above it.
        list.rect(bounds, theme.background);
        let (color, at_rest) = match self.look {
            FootLook::Colorful => {
                let own = theme.ui.footer_button;
                (own, own.with_alpha(FOOT_EDGE))
            }
            FootLook::Muted => (theme.ui.tab_text, theme.ui.divider),
        };
        for Chip { part, words, at } in chips(bounds, context) {
            let is_under =
                is_a_button(part) && context.pointer.is_some_and(|pointer| at.contains(pointer));
            let (strength, edge) = if is_under {
                (FOOT_HOVER_LIFT, color)
            } else {
                (FOOT_LIFT, at_rest)
            };
            let outline = Outline {
                width: LINE,
                color: edge,
            };
            let ground = theme.foreground.with_alpha(strength);
            list.outlined(at, FOOT_RADIUS, ground, Some(outline));
            let icon = Rect::new(
                at.origin.x + FOOT_CHIP_PAD,
                middle(at, FOOT_ICON),
                FOOT_ICON,
                FOOT_ICON,
            );
            list.icon(icon_of(part), icon, color);
            let mut left = icon.right() + FOOT_ICON_GAP;
            for (tone, content) in words {
                let wide = context.text.width(&content, FONT);
                list.text(Text {
                    content,
                    origin: Point::new(left, middle(at, context.text.line_height(FONT))),
                    font: FONT,
                    color: tone_of(tone, color, theme),
                });
                left += wide;
            }
        }
    }

    // All of the strip is its own: a press between two buttons is no pane's.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        if !bounds.contains(at) {
            return None;
        }
        let chips = chips(bounds, context);
        let chip = chips.into_iter().find(|chip| chip.at.contains(at));
        Some(Hit::Foot(chip.map_or(FootHit::Ground, |chip| chip.part)))
    }
}
