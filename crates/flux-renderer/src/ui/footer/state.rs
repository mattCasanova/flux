//! What the strip, as last drawn, holds: its cells, the box of each
//! chip, noted as it was drawn, and what it was drawn from. A hit is
//! answered from those boxes, so it says what is on screen, not what
//! the view asked for.

use super::{ChipKind, FooterLook, FooterView};
use crate::core::CellInstance;
use crate::ui::kit::{Screen, Sends, contains};
use flux_types::Rect;

/// The strip: its cells, what was drawn, whether its last rect had
/// no room, and how many times it has sent the lists to the GPU again.
#[derive(Default)]
pub(crate) struct Footer {
    /// Its cells, painted over the panes and their frames; none when
    /// no strip is drawn.
    pub(crate) instances: Vec<CellInstance>,
    drawn: Option<Drawn>,
    squeezed: bool,
    /// How many times it has sent the lists to the GPU again.
    pub(super) sent: Sends,
}

/// The strip as last drawn.
struct Drawn {
    rect: Rect,
    /// Each chip drawn, its box and its kind, in the order drawn.
    chips: Vec<(Rect, ChipKind)>,
    /// What it was drawn from; `None` once its glyphs went stale.
    from: Option<(FooterView, FooterLook, Screen)>,
}

impl Footer {
    /// Note whether the strip was handed a rect with `room`. True when
    /// it has none now and had some before, or was never handed one:
    /// the one time to say so, not at every frame after.
    pub(super) const fn lost_room(&mut self, room: bool) -> bool {
        let said = !room && !self.squeezed;
        self.squeezed = !room;
        said
    }

    /// Take the strip down. Says whether there was one.
    pub(super) fn take_down(&mut self) -> bool {
        let was = self.drawn.take().is_some();
        self.instances.clear();
        was
    }

    /// Whether the strip was drawn from `view` in `look` in `rect` on
    /// `screen`, so drawing it again would change nothing.
    pub(super) fn is_of(
        &self,
        view: &FooterView,
        look: FooterLook,
        rect: Rect,
        screen: &Screen,
    ) -> bool {
        self.drawn.as_ref().is_some_and(|drawn| {
            drawn.rect == rect
                && drawn.from.as_ref().is_some_and(|(was, in_look, on)| {
                    was == view && *in_look == look && on == screen
                })
        })
    }

    /// Keep what was drawn: the strip in `rect` with `chips`, from
    /// `view` in its look on `screen`.
    pub(super) fn keep(
        &mut self,
        rect: Rect,
        chips: Vec<(Rect, ChipKind)>,
        from: (FooterView, FooterLook, Screen),
    ) {
        self.drawn = Some(Drawn {
            rect,
            chips,
            from: Some(from),
        });
    }

    /// The chip whose box holds (`x`, `y`), as last drawn. A box holds
    /// its left and top edges, not its right and bottom ones.
    pub(super) fn hit(&self, x: f32, y: f32) -> Option<ChipKind> {
        let drawn = self.drawn.as_ref()?;
        drawn
            .chips
            .iter()
            .find(|(rect, _)| contains(rect, x, y))
            .map(|(_, kind)| *kind)
    }

    /// Every glyph placed so far is stale: the strip is drawn again
    /// the next time it is set, whatever it is set to.
    pub(crate) fn forget_glyphs(&mut self) {
        if let Some(drawn) = self.drawn.as_mut() {
            drawn.from = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rect with no room is said once: when the strip comes to have
    /// none, and again only after it has had room.
    #[test]
    fn a_rect_with_no_room_is_said_once_until_it_has_room() {
        let mut footer = Footer::default();
        assert!(footer.lost_room(false), "the first rect with no room");
        assert!(!footer.lost_room(false), "not at the next frame");
        assert!(!footer.lost_room(true), "room is not said");
        assert!(!footer.lost_room(true), "nor room again");
        assert!(footer.lost_room(false), "once more after room");
    }

    /// A point is on the chip whose box holds it, and on none outside
    /// every box.
    #[test]
    fn a_point_is_on_the_chip_whose_box_holds_it() {
        let mut footer = Footer::default();
        assert_eq!(footer.hit(5.0, 5.0), None, "no strip");
        let folder = Rect::new(10.0, 2.0, 50.0, 20.0);
        let changes = Rect::new(64.0, 2.0, 30.0, 20.0);
        let screen = Screen::plain();
        footer.keep(
            Rect::new(0.0, 0.0, 200.0, 24.0),
            vec![(folder, ChipKind::Folder), (changes, ChipKind::Changes)],
            (
                FooterView::default(),
                crate::ui::footer::tests_look(),
                screen,
            ),
        );
        assert_eq!(footer.hit(10.0, 2.0), Some(ChipKind::Folder));
        assert_eq!(footer.hit(59.5, 21.5), Some(ChipKind::Folder));
        assert_eq!(footer.hit(60.0, 10.0), None, "its right edge, the gap");
        assert_eq!(footer.hit(64.0, 10.0), Some(ChipKind::Changes));
        assert_eq!(footer.hit(70.0, 22.0), None, "its foot");
        assert_eq!(footer.hit(150.0, 10.0), None, "the strip past the chips");
        assert!(footer.take_down(), "there was one");
        assert_eq!(footer.hit(10.0, 2.0), None, "taken down");
        assert!(!footer.take_down(), "none now");
    }
}
