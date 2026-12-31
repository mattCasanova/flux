use flux_drawlist::{DrawList, Icon};
use flux_font::{Face, Font, Slant, Weight};
use flux_math::Rect;
use flux_mux::Tab;

use super::{Sidebar, draw, found, rows};
use crate::card::{self, Ink, line};
use crate::changed::{self, Tone};
use crate::constants::{
    CARD_MARGIN, MENU_RADIUS, PAGE_NAME, TAB_CARD_AWAY, TAB_CARD_COUNT_GAP, TAB_CARD_DIM_SIZE,
    TAB_CARD_ICON, TAB_CARD_ICON_GAP, TAB_CARD_PADDING, TAB_CARD_ROW, TAB_CARD_TEXT_SIZE,
    TAB_CARD_TYPED_SIZE, TAB_CARD_WIDTHS, TAB_IS_A_SHELL,
};
use crate::fit;
use crate::one_line::{as_a_line, first_line, folder_said, path_said, quoted_line, title_line};
use crate::view::Context;

const PLAIN: Font = Font::ui(TAB_CARD_TEXT_SIZE, Weight::Regular);
const DIM: Font = Font::ui(TAB_CARD_DIM_SIZE, Weight::Regular);
// What a program said or a person typed, in the terminal's own face.
const TYPED: Font = Font {
    face: Face::Mono,
    size: TAB_CARD_TYPED_SIZE,
    weight: Weight::Regular,
    slant: Slant::Upright,
};

// The old Flux's card of the tab whose row is under the pointer, laid out as
// Warp's: its folder in full, its branch, the title its program set, the
// command that runs there, the line that program gives of what it is
// doing, and what it is, with how much is changed in its repository at that
// line's end. A row says the start of each, and this
// says all of it. Beside the sidebar and level with its row, inside the
// window.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TabCard {
    frame: Rect,
    lines: Vec<Line>,
    // After the last line.
    count: Vec<(Tone, String)>,
}

#[derive(Clone, Debug, PartialEq)]
struct Line {
    icon: Option<Icon>,
    says: String,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Folder,
    Plain,
    Title,
    Typed,
    Said,
    Is,
}

impl Kind {
    const fn font(self) -> Font {
        match self {
            Self::Folder | Self::Plain | Self::Said => PLAIN,
            Self::Title | Self::Typed => TYPED,
            Self::Is => DIM,
        }
    }

    const fn is_dim(self) -> bool {
        matches!(self, Self::Title | Self::Is)
    }
}

const fn before(icon: Option<Icon>) -> f32 {
    match icon {
        Some(_) => TAB_CARD_ICON + TAB_CARD_ICON_GAP,
        None => 0.0,
    }
}

// What is known of a tab, a line each. A tab that holds the settings page is
// that and no more.
fn lines_of(tab: &Tab, context: Context<'_>) -> (Vec<Line>, Vec<(Tone, String)>) {
    let pane = tab.focus();
    if context.frames.page(pane).is_some() {
        let is = Line {
            icon: Some(Icon::Settings),
            says: PAGE_NAME.to_owned(),
            kind: Kind::Is,
        };
        return (vec![is], Vec::new());
    }
    let row = context.frames.row(tab);
    let foot = context.frames.foot(pane);
    let home = context.home;
    let said = foot.folder.as_ref().map(|folder| folder_said(folder, home));
    let kept = || tab.focused().and_then(|focused| focused.folder());
    let folder = said.or_else(|| kept().map(|folder| path_said(folder, home)));
    let branch = foot.branch.as_ref().or(row.branch.as_ref()).map(as_a_line);
    let known = [
        (Some(Icon::FolderFilled), folder, Kind::Folder),
        (Some(Icon::GitBranch), branch, Kind::Plain),
        (None, row.title.as_ref().and_then(title_line), Kind::Title),
        (
            Some(Icon::ChevronRight),
            row.command.as_ref().and_then(first_line),
            Kind::Typed,
        ),
        (None, row.doing.as_ref().and_then(quoted_line), Kind::Said),
        (
            Some(Icon::SquareTerminal),
            Some(TAB_IS_A_SHELL.to_owned()),
            Kind::Is,
        ),
    ];
    let lines = known.into_iter().filter_map(|(icon, says, kind)| {
        let says = says?;
        Some(Line { icon, says, kind })
    });
    let count = foot.changes.and_then(changed::said).unwrap_or_default();
    (lines.collect(), count)
}

impl TabCard {
    // The card of the row under the pointer. None where the pointer is on no
    // row, or the window has no room for a card beside the sidebar. `drawn`
    // is what is drawn of the sidebar, and `window` all the card may lie on.
    pub(crate) fn of(
        sidebar: &Sidebar,
        drawn: Rect,
        window: Rect,
        context: Context<'_>,
    ) -> Option<Self> {
        let at = context.pointer.filter(|at| drawn.contains(*at))?;
        let listed = found::listed(sidebar, context.tabs, context.frames, context.home);
        let mut rows = listed.into_iter().zip(rows::places(drawn));
        let ((_, tab), row) = rows.find(|(_, row)| row.contains(at))?;
        let (lines, count) = lines_of(tab, context);
        // Where the open sidebar ends, so it stays put as a rail slides.
        let left = draw::laid_out_in(sidebar, drawn).right() + TAB_CARD_AWAY;
        let (least, most) = TAB_CARD_WIDTHS;
        let room = (window.right() - CARD_MARGIN - left).min(most);
        if room < least {
            return None;
        }
        let measure = context.text;
        let wide_of = |runs: &[(Tone, String)]| -> f32 {
            let widths = runs.iter().map(|(_, run)| measure.width(run, DIM));
            widths.sum()
        };
        // The count is whole or left off, as half a number is another.
        let inside = |width: f32| 2.0_f32.mul_add(-TAB_CARD_PADDING, width);
        let count_takes = TAB_CARD_COUNT_GAP + wide_of(&count);
        let count = if count.is_empty() || count_takes > inside(room) / 2.0 {
            Vec::new()
        } else {
            count
        };
        let after = |line: &Line| match line.kind {
            Kind::Is if !count.is_empty() => count_takes,
            _ => 0.0,
        };
        let wanted = lines.iter().map(|line| {
            before(line.icon) + measure.width(&line.says, line.kind.font()) + after(line)
        });
        let widest = wanted.fold(0.0_f32, f32::max);
        let width = 2.0_f32
            .mul_add(TAB_CARD_PADDING, widest)
            .ceil()
            .clamp(least, room);
        let cut = |line: Line| {
            let its_room = inside(width) - before(line.icon) - after(&line);
            let font = line.kind.font();
            let says = match line.kind {
                Kind::Folder => fit::cut_path(&line.says, font, its_room, measure),
                Kind::Plain | Kind::Title | Kind::Typed | Kind::Said | Kind::Is => {
                    fit::cut(&line.says, font, its_room, measure)
                }
            };
            says.map(|says| Line { says, ..line })
        };
        let lines: Vec<Line> = lines.into_iter().filter_map(cut).collect();
        let tall: f32 = lines.iter().map(|_| TAB_CARD_ROW).sum();
        let height = 2.0_f32.mul_add(TAB_CARD_PADDING, tall);
        let lowest = window.bottom() - CARD_MARGIN - height;
        let top = row.origin.y.min(lowest).max(window.origin.y + CARD_MARGIN);
        Some(Self {
            frame: Rect::new(left, top, width, height),
            lines,
            count,
        })
    }

    pub(crate) fn draw(&self, context: Context<'_>, list: &mut DrawList) {
        let ui = &context.theme.ui;
        card::shadow(self.frame, MENU_RADIUS, list);
        card::ground(self.frame, MENU_RADIUS, ui, list);
        let left = self.frame.origin.x + TAB_CARD_PADDING;
        let mut top = self.frame.origin.y + TAB_CARD_PADDING;
        for Line { icon, says, kind } in &self.lines {
            let row = Rect::new(left, top, self.frame.size.width, TAB_CARD_ROW);
            top += TAB_CARD_ROW;
            let color = if kind.is_dim() {
                ui.input_dim
            } else {
                ui.input_text
            };
            if let Some(icon) = icon {
                let place = Rect::new(
                    left,
                    card::middle(row, TAB_CARD_ICON).round(),
                    TAB_CARD_ICON,
                    TAB_CARD_ICON,
                );
                list.icon(*icon, place, color);
            }
            let ink = Ink(kind.font(), color);
            let words = line(says.clone(), left + before(*icon), row, ink, context.text);
            list.text(words);
            if *kind == Kind::Is {
                self.draw_count(row, context, list);
            }
        }
    }

    // At the end of its line, each run in its color.
    fn draw_count(&self, row: Rect, context: Context<'_>, list: &mut DrawList) {
        let measure = context.text;
        let widths = self.count.iter().map(|(_, run)| measure.width(run, DIM));
        let mut left = self.frame.right() - TAB_CARD_PADDING - widths.sum::<f32>();
        for (tone, run) in &self.count {
            let color = changed::color_of(*tone, context.theme);
            let wide = measure.width(run, DIM);
            list.text(line(run.clone(), left, row, Ink(DIM, color), measure));
            left += wide;
        }
    }
}
