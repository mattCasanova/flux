use flux_drawlist::DrawList;
use flux_font::Measure;
use flux_math::{Point, Rect};

use flux_keys::Keymap;
use flux_theme::Theme;

use crate::hit::Hit;

// What every view reads and none owns, like SwiftUI's environment.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub theme: &'a Theme,
    // Where the pointer is, while it is over the window.
    pub pointer: Option<Point>,
    // Which keys run what, for a view that shows them.
    pub keymap: &'a Keymap,
    pub text: &'a dyn Measure,
}

// Views are rebuilt from the engine's state on every change, so they
// hold no state of their own. `draw` and `hit` lay out from the same
// bounds, so a press lands on what was drawn there.
pub trait View {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList);
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit>;
}

#[cfg(test)]
pub(crate) mod tests {
    use flux_font::{Font, Measure};
    use flux_input::Modifiers;
    use flux_keys::{Action, Chord, KeySpec, Keymap};
    use flux_math::Point;
    use flux_theme::{DEFAULT_THEME, Theme, Themes};

    use super::Context;

    // Made up, so a test knows every width without a font: each
    // character is as wide as half the font's size.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct HalfItsSize;

    impl Measure for HalfItsSize {
        fn width(&self, content: &str, font: Font) -> f32 {
            let count = u16::try_from(content.chars().count()).unwrap_or(u16::MAX);
            f32::from(count) * font.size / 2.0
        }
    }

    // What a `Context` borrows, with the default theme and one key
    // set the same on every platform.
    pub(crate) struct Given {
        pub(crate) theme: Theme,
        pub(crate) keymap: Keymap,
    }

    pub(crate) const SIDEBAR_CHORD: Chord = Chord::new(
        Modifiers {
            shift: false,
            control: true,
            alt: false,
            super_key: false,
        },
        KeySpec::Char('b'),
    );

    impl Given {
        pub(crate) fn context(&self, pointer: Option<Point>) -> Context<'_> {
            Context {
                theme: &self.theme,
                pointer,
                keymap: &self.keymap,
                text: &HalfItsSize,
            }
        }
    }

    pub(crate) fn given() -> Given {
        Given {
            theme: Themes::built_in()
                .load(DEFAULT_THEME)
                .unwrap_or_else(|error| panic!("{error}"))
                .theme,
            keymap: Keymap::new(&[(Action::ToggleSidebar, SIDEBAR_CHORD)]),
        }
    }
}
