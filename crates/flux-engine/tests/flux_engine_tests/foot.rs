use flux_config::rows::FOOTER_SHOW;
use flux_config::{Config, Footer};
use flux_engine::{ChangesAsked, FaceNamed, Live, News, Router, SettingsRead, StateStart};
use flux_input::{Input, PointerShape};
use flux_keys::{Action, Keymap};
use flux_math::Point;
use flux_mux::Tab;
use flux_paneframe::Changed;
use flux_testscene::HalfItsSize;

use crate::branches::{Panes, hidden, in_folder, prompt, ran};
use crate::drive::{Drive as _, WINDOW, at_any_moment, cells, click, every_pane, start_with};
use crate::fakes::NotingShells;
use crate::live::at_the_start;

// The strip is the last 46 points of the window, beside the sidebar's 230. Its
// first button starts 10 in and 5 down.
const STRIP_TOP: f32 = 554.0;
const ON_THE_FOLDER: Point = Point::new(245.0, 577.0);
const ON_ITS_GROUND: Point = Point::new(990.0, 577.0);
const OVER_THE_STRIP: Point = Point::new(600.0, 300.0);
// Near the far end of the title bar, in a window 1000 wide.
const ON_ITS_BUTTON: Point = Point::new(978.0, 17.0);

fn moves(panes: &mut Panes, to: Point) -> bool {
    panes.router.given(Input::PointerMoved(to))
}

// The main area of the default window is 770 by 566, which holds 35 rows of
// 16 points: 32, with the strip's 46 taken from it.
#[test]
fn the_shells_are_told_the_room_the_strip_leaves_them() {
    let told_at_the_start = |show: bool| {
        let (shells, record) = NotingShells::new();
        let sidebar = Config::default().sidebar;
        let start = StateStart {
            footer: Footer { show, muted: false },
            ..start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells))
        };
        let _router = Router::new(start, at_any_moment(&HalfItsSize));
        record.made()[0].size
    };
    assert_eq!(told_at_the_start(true), cells(96, 32));
    assert_eq!(told_at_the_start(false), cells(96, 35));
}

#[test]
fn the_strip_says_where_the_shell_in_focus_is_and_goes_with_it_to_another_folder() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    assert_eq!(panes.headers(), [""; 0], "its shell has said no folder");
    let asked = panes.asked_by(pane, &[in_folder("/repo"), prompt()].concat());
    assert_eq!(panes.headers(), ["/repo"]);
    assert!(panes.answered(&asked, Some("main")));
    assert_eq!(panes.headers(), ["/repo git:(main)"]);
    assert!(panes.wrote(pane, &in_folder("/Users/someone/src")));
    assert_eq!(
        panes.headers(),
        ["~/src"],
        "its branch is not known until a prompt is drawn there"
    );
}

#[test]
fn the_strip_says_the_pane_in_focus_of_the_tab_in_front() {
    let mut panes = Panes::with_the_strip();
    let first = every_pane(&panes.router)[0];
    panes.writes(first, &[in_folder("/one"), prompt()].concat());
    panes.router.act(Action::NewTab);
    let second = every_pane(&panes.router)[1];
    panes.writes(second, &[in_folder("/two"), prompt()].concat());
    assert_eq!(panes.headers(), ["/two"]);
    panes.router.act(Action::PrevTab);
    assert_eq!(panes.headers(), ["/one"]);
}

// Muted is a setting, taken while Flux runs as any is.
#[test]
fn the_strips_words_go_gray_once_the_settings_file_says_muted() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    panes.writes(pane, &[in_folder("/repo"), prompt()].concat());
    let theme = panes.router.theme().clone();
    let folders_color = |these: &Panes| {
        let list = these.router.drawn();
        let mut on_the_strip = list.texts().filter(|text| text.origin.y >= STRIP_TOP);
        on_the_strip.find_map(|text| (text.content == "/repo").then_some(text.color))
    };
    assert_eq!(folders_color(&panes), Some(theme.ui.footer_button));
    let says = Live {
        footer: Footer {
            show: true,
            muted: true,
        },
        ..at_the_start()
    };
    let read = News::Settings(SettingsRead::Taken {
        live: says,
        theme: Box::new(theme.clone()),
        theme_named: None,
        problems: Vec::new(),
        face: FaceNamed::of(&Config::default()),
    });
    assert!(panes.router.hear(read, at_any_moment(&HalfItsSize)));
    assert_eq!(folders_color(&panes), Some(theme.ui.tab_text));
}

// A button shows the pointer on it, and the rest of the strip does not.
#[test]
fn the_pointer_coming_onto_a_button_or_off_it_is_drawn_and_no_other_move_on_the_strip_is() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    panes.writes(pane, &[in_folder("/repo"), prompt()].concat());
    assert!(!moves(&mut panes, OVER_THE_STRIP));
    assert!(!moves(&mut panes, ON_ITS_GROUND));
    assert!(moves(&mut panes, ON_THE_FOLDER));
    assert!(!moves(&mut panes, Point::new(246.0, 578.0)), "still on it");
    assert!(moves(&mut panes, ON_ITS_GROUND));
    assert_eq!(panes.router.shape(), PointerShape::Arrow);
}

// What a press on a button does is in `foot_picks.rs`.
#[test]
fn a_press_on_the_strips_ground_is_no_panes_and_sends_no_shell_anything() {
    let mut panes = Panes::with_the_strip();
    panes.router.act(Action::SplitDown);
    let [upper, lower] = [0, 1].map(|index| every_pane(&panes.router)[index]);
    panes.writes(lower, &[in_folder("/repo"), prompt()].concat());
    panes.router.act(Action::FocusPaneUp);
    let before = panes.router.drawn();
    assert!(!click(&mut panes.router, ON_ITS_GROUND));
    assert_eq!(panes.router.drawn(), before);
    let in_focus = panes.router.tabs().current_tab().map(Tab::focus);
    assert_eq!(in_focus, Some(upper));
}

// vim, less: a program that takes the whole screen has no prompt for the
// strip's buttons, and has the strip's rows while it does. 32 rows with
// the strip and 35 with none.
#[test]
fn the_strip_goes_while_the_program_in_focus_has_the_whole_screen_and_its_pane_has_the_room() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    panes.writes(pane, &[in_folder("/repo"), prompt()].concat());
    assert_eq!(
        (panes.headers(), panes.rows(pane)),
        (vec!["/repo".to_owned()], 32)
    );

    assert!(panes.wrote(pane, "\x1b[?1049h"));
    assert_eq!((panes.headers(), panes.rows(pane)), (Vec::new(), 35));
    assert!(
        !click(&mut panes.router, ON_THE_FOLDER),
        "no button is there"
    );

    assert!(panes.wrote(pane, "\x1b[?1049l"));
    assert_eq!(
        (panes.headers(), panes.rows(pane)),
        (vec!["/repo".to_owned()], 32)
    );
}

// The strip says the pane in focus, so it is there for a prompt beside a
// program that has its own pane's whole screen.
#[test]
fn the_strip_is_there_for_a_pane_in_focus_beside_one_whose_program_has_the_whole_screen() {
    let mut panes = Panes::with_the_strip();
    panes.router.act(Action::SplitRight);
    let [left, right] = [0, 1].map(|index| every_pane(&panes.router)[index]);
    panes.writes(left, &[in_folder("/one"), prompt()].concat());
    panes.writes(right, &[in_folder("/two"), prompt()].concat());
    panes.writes(right, "\x1b[?1049h");
    assert_eq!(panes.headers(), [""; 0], "the one in focus has it");
    panes.router.act(Action::FocusPaneLeft);
    assert_eq!(panes.headers().last().map(String::as_str), Some("/one"));
}

// Its action, by the button at the title bar's far end. The settings
// file is asked to say each, so Flux opens as it was left.
#[test]
fn the_strips_action_and_its_button_take_it_away_and_bring_it_back_and_save_each() {
    let mut panes = Panes::with_the_strip();
    let pane = every_pane(&panes.router)[0];
    panes.writes(pane, &[in_folder("/repo"), prompt()].concat());
    panes.router.act(Action::ToggleFooter);
    assert_eq!((panes.headers(), panes.rows(pane)), (Vec::new(), 35));
    assert!(click(&mut panes.router, ON_ITS_BUTTON));
    assert_eq!(
        (panes.headers(), panes.rows(pane)),
        (vec!["/repo".to_owned()], 32)
    );
    assert_eq!(
        panes.router.asked_to_save(),
        [FOOTER_SHOW.set_to(false), FOOTER_SHOW.set_to(true)]
    );
}

pub(crate) const fn changed(files: usize, added: usize, removed: usize) -> Changed {
    Changed {
        files,
        added,
        removed,
        and_more: false,
    }
}

// The prompt of a pane in `/repo`, and what git was asked of it.
fn in_a_repository(panes: &mut Panes) -> ChangesAsked {
    let pane = every_pane(&panes.router)[0];
    panes.writes(pane, &[in_folder("/repo"), prompt()].concat());
    let asked = panes.count_asked();
    assert_eq!((asked.pane, &asked.folder), (pane, &hidden("/repo")));
    asked
}

#[test]
fn git_is_asked_what_is_changed_at_each_prompt_and_the_strip_says_its_answer() {
    let mut panes = Panes::with_the_strip();
    let first = in_a_repository(&mut panes);
    assert_eq!(panes.strip(), ["/repo"], "git has not said yet");
    assert!(panes.counted(&first, Some(changed(3, 58, 9))));
    assert_eq!(panes.strip(), ["/repo", "3 \u{b7} ", "+58 ", "\u{2212}9"]);
    assert!(!panes.counted(&first, Some(changed(3, 58, 9))));
    // The next prompt asks again, and the count stands until git answers.
    panes.writes(first.pane, &ran("touch one-more"));
    let second = panes.count_asked();
    assert_eq!((&second.folder, second.pane), (&first.folder, first.pane));
    assert_ne!(second.prompt, first.prompt);
    assert_eq!(panes.strip().len(), 4);
    assert!(panes.counted(&second, Some(changed(0, 0, 0))));
    assert_eq!(panes.strip(), ["/repo"], "nothing is changed");
}

#[test]
fn a_count_is_of_the_folder_git_was_asked_of_and_no_other() {
    let mut panes = Panes::with_the_strip();
    let asked = in_a_repository(&mut panes);
    let pane = asked.pane;
    let elsewhere = ChangesAsked {
        folder: hidden("/elsewhere"),
        ..asked.clone()
    };
    assert!(!panes.counted(&elsewhere, Some(changed(7, 7, 7))));
    assert_eq!(panes.strip(), ["/repo"]);
    assert!(panes.counted(&asked, Some(changed(1, 2, 3))));
    // The shell goes on: what is changed there is not known until a prompt
    // is drawn there, and git says.
    assert!(panes.wrote(pane, &in_folder("/other")));
    assert_eq!(panes.strip(), ["/other"]);
    // A folder in no repository, or a git that gave no answer.
    assert!(panes.wrote(pane, &in_folder("/repo")));
    assert_eq!(panes.strip().len(), 4);
    assert!(panes.counted(&asked, None));
    assert_eq!(panes.strip(), ["/repo"]);
}

#[test]
fn more_files_than_git_was_read_of_are_said_as_more() {
    let mut panes = Panes::with_the_strip();
    let asked = in_a_repository(&mut panes);
    let more = Changed {
        and_more: true,
        ..changed(80_000, 5, 0)
    };
    assert!(panes.counted(&asked, Some(more)));
    assert_eq!(
        panes.strip(),
        ["/repo", "80000+ \u{b7} ", "+5 ", "\u{2212}0"]
    );
}

// The headers say it too (`header_counts.rs`).
#[test]
fn git_is_asked_whether_or_not_the_strip_shows() {
    let mut panes = Panes::new();
    let _asked = in_a_repository(&mut panes);
}

// Another program may have changed a file while Flux was behind it.
#[test]
fn git_is_asked_again_when_the_window_comes_to_the_front() {
    let mut panes = Panes::with_the_strip();
    let first = in_a_repository(&mut panes);
    panes.router.given(Input::FocusLost);
    assert_eq!(panes.counts_asked(), []);
    panes.router.given(Input::FocusGained);
    assert_eq!(panes.counts_asked(), [first], "of the same prompt");
}

// The count says and does nothing more at a press: it is lit as no button
// is, and the pointer over it is the arrow.
#[test]
fn the_count_is_no_button() {
    let mut panes = Panes::with_the_strip();
    let asked = in_a_repository(&mut panes);
    assert!(panes.counted(&asked, Some(changed(3, 58, 9))));
    let on_the_count = panes
        .router
        .drawn()
        .texts()
        .find(|text| text.content.starts_with('+'))
        .map(|text| text.origin)
        .expect("the count is drawn");
    assert!(!moves(&mut panes, on_the_count), "nothing is lit");
    assert!(!click(&mut panes.router, on_the_count));
}
