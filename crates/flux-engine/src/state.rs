use std::path::PathBuf;

use flux_renderer::{DrawList, Rect};
use flux_views::{Action, Context, Point, Root, Scale, View};
use flux_window::{Button, Input, Modifiers, PixelSize, Press};

use crate::constants::THEME;
use crate::keys::Keymap;
use crate::pane::Pane;

// Everything Flux knows, with no window and no GPU, so a test drives
// it the way the window does: inputs in, a draw list out.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State {
    size: PixelSize,
    scale: Scale,
    pointer: Option<Point>,
    modifiers: Modifiers,
    keymap: Keymap,
    home: Option<PathBuf>,
    // One tab with one pane until steps 12 and 13.
    pane: Pane,
    sidebar_shown: bool,
    quitting: bool,
}

impl State {
    // The first pane starts at home, as the old Flux's shell did.
    pub(crate) fn new(
        size: PixelSize,
        scale: Scale,
        keymap: Keymap,
        home: Option<PathBuf>,
    ) -> Self {
        Self {
            size,
            scale,
            pointer: None,
            modifiers: Modifiers::default(),
            keymap,
            pane: Pane::new(home.clone()),
            home,
            sidebar_shown: true,
            quitting: false,
        }
    }

    pub(crate) const fn resize(&mut self, size: PixelSize) {
        self.size = size;
    }

    // True when what is drawn has changed.
    #[must_use]
    pub(crate) fn input(&mut self, input: Input) -> bool {
        match input {
            Input::Key(key) => self
                .keymap
                .action_for(&key, self.modifiers)
                .map(|action| self.run(action))
                .is_some(),
            Input::Modifiers(modifiers) => {
                self.modifiers = modifiers;
                false
            }
            Input::PointerMoved(position) => {
                self.pointer = Some(Point::new(position.x, position.y));
                false
            }
            Input::PointerLeft => {
                self.pointer = None;
                false
            }
            Input::Button {
                button: Button::Left,
                press: Press::Pressed,
            } => self.click(),
            Input::Scale(scale) => {
                self.scale = Scale(scale);
                true
            }
            // macOS gives no frame to draw into until the window is on
            // screen, so the first frames at launch are lost: draw again
            // once it shows.
            Input::Shown => true,
            Input::QuitRequested => {
                self.quit();
                false
            }
            Input::Button { .. }
            | Input::Wheel(_)
            | Input::FocusGained
            | Input::FocusLost
            | Input::Hidden => false,
        }
    }

    // Every way to do something ends here: a key, a click, and later
    // the menu and the command palette.
    pub(crate) fn run(&mut self, action: Action) {
        log::debug!("action: {action:?}");
        match action {
            Action::ToggleSidebar => self.sidebar_shown = !self.sidebar_shown,
            // One tab with one pane until tabs and panes come (steps 12
            // and 13): this pane is the last, and closing the last pane
            // of the last tab quits.
            Action::ClosePane => self.quit(),
        }
    }

    pub(crate) const fn quitting(&self) -> bool {
        self.quitting
    }

    // Every way out comes through here, so this is where Flux will ask
    // first while a program runs.
    fn quit(&mut self) {
        log::info!("quitting");
        self.quitting = true;
    }

    pub(crate) fn draw_list(&self) -> DrawList {
        let title = self.title();
        let mut list = DrawList::new();
        self.root(&title)
            .draw(self.bounds(), self.context(), &mut list);
        list
    }

    fn click(&mut self) -> bool {
        let Some(at) = self.pointer else {
            return false;
        };
        let title = self.title();
        self.root(&title)
            .click(self.bounds(), self.context(), at)
            .map(|action| self.run(action))
            .is_some()
    }

    fn title(&self) -> String {
        self.pane.title(self.home.as_deref())
    }

    const fn root<'a>(&self, title: &'a str) -> Root<'a> {
        Root {
            sidebar_shown: self.sidebar_shown,
            title,
        }
    }

    const fn context(&self) -> Context<'static> {
        Context {
            theme: &THEME,
            scale: self.scale,
        }
    }

    const fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, side(self.size.width), side(self.size.height))
    }
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "a window's side is far below 2^24, where an f32 stops counting whole pixels"
)]
const fn side(pixels: u32) -> f32 {
    pixels as f32
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use flux_renderer::{Color, Rect};
    use flux_views::{Action, Scale};
    use flux_window::{Button, Input, Key, KeyInput, Modifiers, PixelPosition, PixelSize, Press};

    use super::State;
    use crate::constants::{DEFAULT_KEYS, LEADER, THEME};
    use crate::keys::{Binding, Keymap};

    const HOME: &str = "/Users/someone";
    const WINDOW: PixelSize = PixelSize {
        width: 1000,
        height: 600,
    };
    const ON_THE_BUTTON: PixelPosition = PixelPosition { x: 20.0, y: 20.0 };
    const IN_THE_MAIN_AREA: PixelPosition = PixelPosition { x: 600.0, y: 300.0 };

    fn flux() -> State {
        State::new(
            WINDOW,
            Scale(1.0),
            Keymap::new(DEFAULT_KEYS),
            Some(PathBuf::from(HOME)),
        )
    }

    fn press_key(state: &mut State, letter: &str, modifiers: Modifiers) -> bool {
        assert!(
            !state.input(Input::Modifiers(modifiers)),
            "a modifier alone draws nothing"
        );
        state.input(Input::Key(KeyInput {
            logical: Key::Character(letter.to_owned()),
            unmodified: Key::Character(letter.to_owned()),
            text: None,
            press: Press::Pressed,
            repeat: false,
        }))
    }

    fn click(state: &mut State, at: PixelPosition) -> bool {
        assert!(
            !state.input(Input::PointerMoved(at)),
            "moving draws nothing yet"
        );
        state.input(Input::Button {
            button: Button::Left,
            press: Press::Pressed,
        })
    }

    fn sidebar_drawn(state: &State) -> Option<Rect> {
        state
            .draw_list()
            .rects()
            .find(|&(_, color)| color == THEME.sidebar)
            .map(|(rect, _)| rect)
    }

    #[test]
    fn flux_opens_with_the_sidebar_shown() {
        assert_eq!(
            sidebar_drawn(&flux()),
            Some(Rect::new(0.0, 0.0, 230.0, 600.0))
        );
    }

    #[test]
    fn running_toggle_sidebar_hides_it_then_shows_it() {
        let mut state = flux();
        state.run(Action::ToggleSidebar);
        assert_eq!(sidebar_drawn(&state), None);
        state.run(Action::ToggleSidebar);
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn the_leader_and_b_run_toggle_sidebar() {
        let mut state = flux();
        assert!(press_key(&mut state, "b", LEADER));
        assert_eq!(sidebar_drawn(&state), None);
    }

    #[test]
    fn b_without_the_leader_changes_nothing() {
        let mut state = flux();
        assert!(!press_key(&mut state, "b", Modifiers::default()));
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn a_click_on_the_button_runs_toggle_sidebar_both_ways() {
        let mut state = flux();
        assert!(click(&mut state, ON_THE_BUTTON));
        assert_eq!(sidebar_drawn(&state), None);
        assert!(click(&mut state, ON_THE_BUTTON));
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn a_click_in_the_main_area_changes_nothing() {
        let mut state = flux();
        assert!(!click(&mut state, IN_THE_MAIN_AREA));
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn a_click_after_the_pointer_left_the_window_changes_nothing() {
        let mut state = flux();
        assert!(!state.input(Input::PointerMoved(ON_THE_BUTTON)));
        assert!(!state.input(Input::PointerLeft));
        let pressed = state.input(Input::Button {
            button: Button::Left,
            press: Press::Pressed,
        });
        assert!(!pressed);
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn a_remapped_key_runs_the_action_and_the_old_one_does_not() {
        let remapped = Keymap::new(&[Binding {
            key: 'e',
            modifiers: LEADER,
            action: Action::ToggleSidebar,
        }]);
        let mut state = State::new(WINDOW, Scale(1.0), remapped, Some(PathBuf::from(HOME)));
        assert!(!press_key(&mut state, "b", LEADER));
        assert!(sidebar_drawn(&state).is_some());
        assert!(press_key(&mut state, "e", LEADER));
        assert_eq!(sidebar_drawn(&state), None);
    }

    #[test]
    fn a_new_scale_redraws_at_the_new_size() {
        let mut state = flux();
        assert!(state.input(Input::Scale(2.0)));
        assert_eq!(
            sidebar_drawn(&state),
            Some(Rect::new(0.0, 0.0, 460.0, 600.0))
        );
    }

    #[test]
    fn flux_opens_not_quitting() {
        assert!(!flux().quitting());
    }

    #[test]
    fn the_leader_and_w_close_the_last_pane_and_quit() {
        let mut state = flux();
        assert!(press_key(&mut state, "w", LEADER));
        assert!(state.quitting());
    }

    #[test]
    fn w_without_the_leader_does_not_quit() {
        let mut state = flux();
        assert!(!press_key(&mut state, "w", Modifiers::default()));
        assert!(!state.quitting());
    }

    #[test]
    fn the_close_button_quits_while_nothing_runs() {
        let mut state = flux();
        assert!(!state.input(Input::QuitRequested));
        assert!(state.quitting());
    }

    #[test]
    fn the_window_coming_on_screen_redraws_it() {
        let mut state = flux();
        assert!(state.input(Input::Shown));
        assert!(!state.input(Input::Hidden));
    }

    #[test]
    fn a_resize_lays_out_again() {
        let mut state = flux();
        state.resize(PixelSize {
            width: 500,
            height: 300,
        });
        assert_eq!(
            sidebar_drawn(&state),
            Some(Rect::new(0.0, 0.0, 230.0, 300.0))
        );
        let main = state
            .draw_list()
            .rects()
            .find(|&(_, color)| color == THEME.background)
            .map(|(rect, _)| rect);
        assert_eq!(main, Some(Rect::new(230.0, 0.0, 270.0, 300.0)));
    }

    #[test]
    fn the_theme_colors_are_the_ones_drawn() {
        let list = flux().draw_list();
        let colors: Vec<Color> = list.rects().map(|(_, color)| color).collect();
        assert!(colors.contains(&THEME.sidebar));
        assert!(colors.contains(&THEME.background));
        assert!(colors.contains(&THEME.tab));
        let icons: Vec<Color> = list.icons().map(|(_, _, color)| color).collect();
        assert_eq!(icons, [THEME.icon]);
        let texts: Vec<Color> = list.texts().map(|text| text.color).collect();
        assert_eq!(texts, [THEME.tab_text]);
    }

    #[test]
    fn the_first_tab_starts_at_home_and_is_called_by_it() {
        let list = flux().draw_list();
        let titles: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
        assert_eq!(titles, ["~"]);
    }

    #[test]
    fn with_the_sidebar_hidden_no_title_is_drawn() {
        let mut state = flux();
        state.run(Action::ToggleSidebar);
        assert_eq!(state.draw_list().texts().count(), 0);
    }
}
