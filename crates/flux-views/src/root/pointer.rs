use flux_drawlist::{DrawList, Part};
use flux_math::Rect;

use super::{Layout, Root};
use crate::foot;
use crate::sidebar::{self, TabCard};
use crate::view::{Context, View as _};

// Last, so it lies over whatever is under its button. The pointer is on
// one button at most, so there is one tooltip at most. And the card of the
// row under the pointer, beside it: over the panes.
pub(super) fn draw(
    root: &Root<'_>,
    layout: &Layout,
    bounds: Rect,
    (below, context): (Context<'_>, Context<'_>),
    list: &mut DrawList,
) {
    let tooltip = root
        .title_bar_tooltip(layout.title_bar, below)
        .or_else(|| {
            layout
                .sidebar
                .and_then(|sidebar| sidebar::tooltip(sidebar, below))
        })
        .or_else(|| layout.foot.and_then(|foot| foot::tooltip(foot, below)));
    if let Some(tooltip) = tooltip {
        list.part(Part::Tooltip, |list| tooltip.draw(bounds, context, list));
    }
    let card = layout
        .sidebar
        .and_then(|sidebar| TabCard::of(root.sidebar, sidebar, bounds, below));
    if let Some(card) = card {
        card.draw(context, list);
    }
}
