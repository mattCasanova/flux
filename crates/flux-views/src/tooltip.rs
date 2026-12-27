use flux_drawlist::{DrawList, Text};
use flux_font::{Font, Weight};
use flux_keys::{Action, Chord};
use flux_math::{Point, Rect};

use crate::card;
use crate::constants::{
    TOOLTIP_DROP, TOOLTIP_GAP, TOOLTIP_PADDING_X, TOOLTIP_PADDING_Y, TOOLTIP_RADIUS,
    TOOLTIP_TEXT_SIZE,
};
use crate::hit::Hit;
use crate::view::{Context, View};

const FONT: Font = Font::ui(TOOLTIP_TEXT_SIZE, Weight::Regular);

// What a button does and the keys that do it too, in a box hung under
// the button (`anchor`), or over it where the window ends under it. Its
// bounds are the window's, which it stays inside. The keys are read from
// the keymap, so a key the settings file rebinds is the one shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tooltip {
    pub(crate) tells: Tells,
    pub(crate) anchor: Rect,
}

// What a press on the button does: an action, named as the menus name it,
// or what no key does, in words of the button's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tells {
    Action(Action),
    Words(&'static str),
}

impl Tells {
    const fn label(self) -> &'static str {
        match self {
            Self::Action(action) => action.label(),
            Self::Words(words) => words,
        }
    }

    fn keys(self, context: Context<'_>) -> Option<String> {
        match self {
            Self::Action(action) => context.keymap.chord_for(action).map(Chord::to_symbols),
            Self::Words(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Layout {
    frame: Rect,
    label: Point,
    keys: Option<(String, Point)>,
}

impl Tooltip {
    fn layout(self, window: Rect, context: Context<'_>) -> Layout {
        let label_width = context.text.width(self.tells.label(), FONT);
        let keys = self.tells.keys(context);
        let keys_width = keys
            .as_deref()
            .map_or(0.0, |keys| TOOLTIP_GAP + context.text.width(keys, FONT));
        let width = 2.0 * TOOLTIP_PADDING_X + label_width + keys_width;
        let middle = self.anchor.origin.x + self.anchor.size.width / 2.0;
        // On a whole point, so the box and its text land on the same pixels.
        let left = card::kept_in(middle - width / 2.0, width, window).round();
        let tall = context.text.line_height(FONT) + 2.0 * TOOLTIP_PADDING_Y;
        let under = self.anchor.bottom() + TOOLTIP_DROP;
        let top = if under + tall > window.bottom() {
            self.anchor.origin.y - TOOLTIP_DROP - tall
        } else {
            under
        };
        let text_left = left + TOOLTIP_PADDING_X;
        let text_top = top + TOOLTIP_PADDING_Y;
        Layout {
            frame: Rect::new(left, top, width, tall),
            label: Point::new(text_left, text_top),
            keys: keys.map(|keys| {
                let keys_left = text_left + label_width + TOOLTIP_GAP;
                (keys, Point::new(keys_left, text_top))
            }),
        }
    }
}

impl View for Tooltip {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let ui = &context.theme.ui;
        let layout = self.layout(bounds, context);
        card::ground(layout.frame, TOOLTIP_RADIUS, ui, list);
        list.text(Text {
            content: self.tells.label().to_owned(),
            origin: layout.label,
            font: FONT,
            color: ui.popup_file,
        });
        if let Some((keys, origin)) = layout.keys {
            list.text(Text {
                content: keys,
                origin,
                font: FONT,
                // Not a dimmer color: none of the theme's is checked
                // to be readable on a menu's background.
                color: ui.popup_file,
            });
        }
    }

    // The pointer is on the button while this shows, never on it.
    fn hit(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Hit> {
        None
    }
}

#[cfg(test)]
mod tests {
    use flux_drawlist::{DrawList, Outline};
    use flux_keys::{Action, Keymap};
    use flux_math::{Point, Rect};
    use flux_testscene::{Given, SIDEBAR_CHORD, given};

    use super::{Layout, Tells, Tooltip};
    use crate::view::tests::AsContext as _;
    use crate::view::{Context, View};

    const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
    // A Mac's sidebar button, and one far from any edge.
    const BUTTON: Rect = Rect::new(78.0, 0.0, 28.0, 34.0);
    const MID_WINDOW: Rect = Rect::new(486.0, 0.0, 28.0, 34.0);
    // The made-up measure gives 6 points a character at this size:
    // "Toggle sidebar" is 84 wide.
    const LABEL_WIDTH: f32 = 84.0;

    fn tip(anchor: Rect) -> Tooltip {
        Tooltip {
            tells: Tells::Action(Action::ToggleSidebar),
            anchor,
        }
    }

    fn keys_width(context: Context<'_>) -> f32 {
        context.text.width(&SIDEBAR_CHORD.to_symbols(), super::FONT)
    }

    fn no_keys() -> Given {
        Given {
            keymap: Keymap::new(&[]),
            ..given()
        }
    }

    #[test]
    fn the_box_hangs_under_the_middle_of_its_button_around_the_name_and_the_keys() {
        let given = given();
        let context = given.context(None);
        let width = 8.0 + LABEL_WIDTH + 8.0 + keys_width(context) + 8.0;
        let left = (500.0 - width / 2.0).round();
        assert_eq!(
            tip(MID_WINDOW).layout(WINDOW, context),
            Layout {
                frame: Rect::new(left, 38.0, width, 12.0 * 1.3 + 10.0),
                label: Point::new(left + 8.0, 43.0),
                keys: Some((
                    SIDEBAR_CHORD.to_symbols(),
                    Point::new(left + 8.0 + LABEL_WIDTH + 8.0, 43.0)
                )),
            }
        );
    }

    #[test]
    fn an_action_no_key_runs_has_its_name_alone() {
        let given = no_keys();
        let layout = tip(MID_WINDOW).layout(WINDOW, given.context(None));
        assert_eq!(layout.keys, None);
        assert_eq!(
            layout.frame,
            Rect::new(450.0, 38.0, LABEL_WIDTH + 16.0, 12.0 * 1.3 + 10.0)
        );
    }

    #[test]
    fn a_key_the_settings_rebind_is_the_one_shown() {
        let given = given();
        let list = drawn(tip(BUTTON), &given, WINDOW);
        let said: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
        assert_eq!(said, ["Toggle sidebar", &SIDEBAR_CHORD.to_symbols()]);
    }

    #[test]
    fn near_the_windows_left_edge_it_stays_inside_the_window() {
        let given = no_keys();
        let at_the_edge = Rect::new(0.0, 0.0, 28.0, 34.0);
        let layout = tip(at_the_edge).layout(WINDOW, given.context(None));
        assert_eq!(layout.frame.origin, Point::new(4.0, 38.0));
    }

    #[test]
    fn near_the_windows_right_edge_it_stays_inside_the_window() {
        let given = no_keys();
        let at_the_edge = Rect::new(972.0, 0.0, 28.0, 34.0);
        let layout = tip(at_the_edge).layout(WINDOW, given.context(None));
        assert_eq!(layout.frame.right(), 996.0);
    }

    #[test]
    fn in_a_window_too_narrow_for_it_its_start_shows() {
        let given = no_keys();
        let narrow = Rect::new(0.0, 0.0, 60.0, 600.0);
        let layout = tip(BUTTON).layout(narrow, given.context(None));
        assert_eq!(layout.frame.origin.x, 4.0);
    }

    #[test]
    fn it_is_a_round_box_in_the_menu_color_with_a_thin_line_round_it() {
        let given = given();
        let ui = &given.theme.ui;
        let list = drawn(tip(BUTTON), &given, WINDOW);
        let frame = tip(BUTTON).layout(WINDOW, given.context(None)).frame;
        assert_eq!(list.rects().collect::<Vec<_>>(), [(frame, ui.popup_bg)]);
        assert_eq!(
            list.shaped().collect::<Vec<_>>(),
            [(
                frame,
                6.0,
                Some(Outline {
                    width: 1.0,
                    color: ui.divider
                })
            )]
        );
    }

    #[test]
    fn the_name_and_the_keys_are_in_the_menu_text_color() {
        let given = given();
        let ui = &given.theme.ui;
        let list = drawn(tip(BUTTON), &given, WINDOW);
        let colors: Vec<_> = list.texts().map(|text| text.color).collect();
        assert_eq!(colors, [ui.popup_file, ui.popup_file]);
        assert!(list.texts().all(|text| text.font == super::FONT));
    }

    #[test]
    fn a_point_on_it_hits_nothing() {
        let given = given();
        let at = Point::new(92.0, 45.0);
        assert_eq!(tip(BUTTON).hit(WINDOW, given.context(None), at), None);
    }

    fn drawn(tooltip: Tooltip, given: &Given, window: Rect) -> DrawList {
        let mut list = DrawList::new();
        tooltip.draw(window, given.context(None), &mut list);
        list
    }
}
