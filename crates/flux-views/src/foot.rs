use flux_cells::Ansi;
use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Outline, Text};
use flux_font::{Face, Font, Slant, Weight};
use flux_math::{Point, Rect};
use flux_mux::Tab;
use flux_paneframe::HiddenBytes;
use flux_theme::Theme;

use crate::constants::{
    FOOT_CHIP_PAD, FOOT_GAP, FOOT_HOVER_EDGE, FOOT_HOVER_LIFT, FOOT_ICON, FOOT_ICON_GAP,
    FOOT_INSET, FOOT_LIFT, FOOT_PAD, FOOT_RADIUS, FOOT_TEXT_SIZE, LINE,
};
use crate::fit;
use crate::hit::{FootHit, Hit};
use crate::one_line::{as_a_line, folder_said};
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
// there. Plain values, worked out by whoever keeps the shells at each
// draw.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FootSays {
    // Named from the root.
    pub folder: Option<HiddenBytes>,
    pub branch: Option<HiddenBytes>,
}

// The old Flux's strip of buttons at the window's foot, which is its
// bounds: the folder of the pane in focus and its branch, so a box need
// say neither. A shell that has not said its folder has no button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FootStrip;

#[derive(Clone, Debug, PartialEq)]
struct Chip {
    part: FootHit,
    words: String,
    at: Rect,
}

// Where the strip is short, the folder is cut to its last name, then the
// branch is cut and left off, then the rest of the folder: the old Flux's
// order.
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
    let branch = says.branch.as_ref().and_then(|branch| {
        let left = room - least - AROUND_THE_WORDS;
        fit::cut_between(&as_a_line(branch), ["", ""], FONT, left, measure)
    });
    let taken = branch
        .as_ref()
        .map_or(0.0, |branch| wide(branch) + FOOT_GAP);
    let folder = fit::cut_path(&folder, FONT, room - taken - AROUND_THE_WORDS, measure);
    let mut left = bounds.origin.x + FOOT_PAD;
    let said = [(FootHit::Folder, folder), (FootHit::Branch, branch)];
    let chips = said.into_iter().filter_map(|(part, words)| {
        let words = words?;
        let at = Rect::new(
            left,
            bounds.origin.y + FOOT_INSET,
            wide(&words),
            bounds.size.height - FOOT_INSET * 2.0,
        );
        left = at.right() + FOOT_GAP;
        Some(Chip { part, words, at })
    });
    chips.collect()
}

// The old Flux's: the folder in the terminal's blue, the branch in the
// text's color.
fn color_of(part: FootHit, theme: &Theme) -> Color {
    match part {
        FootHit::Folder => theme.indexed(Ansi::Blue.number()),
        FootHit::Branch | FootHit::Ground => theme.foreground,
    }
}

const fn icon_of(part: FootHit) -> Icon {
    match part {
        FootHit::Folder | FootHit::Ground => Icon::Folder,
        FootHit::Branch => Icon::GitBranch,
    }
}

fn middle(of: Rect, tall: f32) -> f32 {
    of.origin.y + (of.size.height - tall) / 2.0
}

impl View for FootStrip {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let theme = context.theme;
        // The main area's ground ends above it.
        list.rect(bounds, theme.background);
        for Chip { part, words, at } in chips(bounds, context) {
            let color = color_of(part, theme);
            let is_under = context.pointer.is_some_and(|pointer| at.contains(pointer));
            let (strength, edge) = if is_under {
                (FOOT_HOVER_LIFT, color.with_alpha(FOOT_HOVER_EDGE))
            } else {
                (FOOT_LIFT, theme.ui.divider)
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
            list.text(Text {
                content: words,
                origin: Point::new(
                    icon.right() + FOOT_ICON_GAP,
                    middle(at, context.text.line_height(FONT)),
                ),
                font: FONT,
                color,
            });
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
