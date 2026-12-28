use flux_font::{Font, Measure};

use super::MenuRow;
use super::draw::number;
use super::kind::SAYS;
use crate::constants::{
    MENU_ICON, MENU_ICON_GAP, MENU_LABEL_GAP, MENU_LEAST_NAME, MENU_LEAST_WIDTH, MENU_MOST_NAME,
    MENU_PADDING, MENU_ROW_PADDING, TEXT_SIZE, TITLED_LEAST_NAME,
};
use crate::one_line::in_a_line;

// How a row's width is shared out.
pub(super) struct Columns {
    // Whether any row has an icon: then every name starts after its room.
    pub(super) has_icons: bool,
    pub(super) name: f32,
    pub(super) has_labels: bool,
    // And not each after its name.
    pub(super) labels_are_at_the_right: bool,
    pub(super) width: f32,
}

impl Columns {
    // The name gives way first, down to a few cells of it; then what the row
    // says goes; and then the name gives way again. None where not a cell of it
    // fits.
    pub(super) fn of(
        rows: &[(usize, MenuRow)],
        most: f32,
        face: Font,
        text: &dyn Measure,
    ) -> Option<Self> {
        let widest = |widths: &mut dyn Iterator<Item = f32>| widths.fold(0.0, f32::max);
        let cell = text.cell(TEXT_SIZE).width;
        let cells = |count: usize| number(count) * cell;
        let names = rows.iter().map(|(_, row)| in_a_line(&row.name));
        let longest = widest(&mut names.map(|name| text.width(&name, face)));
        let longest = longest.clamp(cell, cells(MENU_MOST_NAME));
        let labels = rows.iter().map(|(_, row)| text.width(&row.says, SAYS));
        let label = MENU_LABEL_GAP + widest(&mut { labels });
        let has_icons = has_icons(rows);
        let fixed = fixed(has_icons);
        let beside = most - fixed - label;
        let has_labels = beside >= longest.min(cells(MENU_LEAST_NAME));
        let room = if has_labels { beside } else { most - fixed };
        let name = longest.min(room);
        let all = fixed + name + if has_labels { label } else { 0.0 };
        (name >= cell).then(|| Self {
            has_icons,
            name,
            has_labels,
            labels_are_at_the_right: false,
            width: all.max(MENU_LEAST_WIDTH).min(most).ceil(),
        })
    }

    // All the width there is. What the rows say goes first, where a name would
    // have too few cells beside it.
    pub(super) fn across(rows: &[(usize, MenuRow)], most: f32, text: &dyn Measure) -> Option<Self> {
        let cell = text.cell(TEXT_SIZE).width;
        let labels = rows.iter().map(|(_, row)| text.width(&row.says, SAYS));
        let label = MENU_LABEL_GAP + labels.fold(0.0, f32::max);
        let has_icons = has_icons(rows);
        let fixed = fixed(has_icons);
        let beside = most - fixed - label;
        let has_labels = beside >= number(TITLED_LEAST_NAME) * cell;
        let name = if has_labels { beside } else { most - fixed };
        (name >= cell).then(|| Self {
            has_icons,
            name,
            has_labels,
            labels_are_at_the_right: true,
            width: most.floor(),
        })
    }
}

fn has_icons(rows: &[(usize, MenuRow)]) -> bool {
    rows.iter().any(|(_, row)| row.icon.is_some())
}

// What a row's width holds beside its name and what it says.
fn fixed(has_icons: bool) -> f32 {
    let icons = if has_icons {
        MENU_ICON + MENU_ICON_GAP
    } else {
        0.0
    };
    2.0 * (MENU_PADDING + MENU_ROW_PADDING) + icons
}
