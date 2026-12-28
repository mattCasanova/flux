use std::time::Duration;

use flux_engine::News;
use flux_input::{Button, Input, NamedKey, Press};
use flux_keys::Action;
use flux_math::Point;
use flux_testscene::{named, typed};
use flux_theme::Themes;

use crate::Step;
use crate::headers::{BUILD, FIX, LIST, LONG, MAIN, PROJECT, Ran, STATUS, Session, session, wrote};

// The sidebar's rows, a tab for each thing a row says of its shell: made-up
// sessions, of which some went on after their tab went behind.
pub(crate) const ROWS: &str = "rows";
pub(crate) const RAIL: &str = "rows-rail";
// The rail with the pointer on it, a fifth of its way through the time it
// takes to open: about half open.
pub(crate) const OPENING: &str = "rows-opening";
// The pointer on a row: its buttons over it and its card beside it.
pub(crate) const POINTED_AT: &str = "rows-card";
// Over those rows and the pane beside them: the list of things to do, the same
// with a word typed and the pointer on a row, and the sheet of keys.
pub(crate) const PALETTE: &str = "palette";
pub(crate) const PALETTE_TYPED: &str = "palette-typed";
pub(crate) const SHORTCUTS: &str = "shortcuts";
// The list of themes, moved down a few rows: the window is in the colors of
// the one chosen.
pub(crate) const THEMES: &str = "themes";
const DOWN_THE_THEMES: usize = 4;
// A tab's menu: let down from the button over its row, and from where a
// right press on its row was.
pub(crate) const MORE: &str = "rows-more";
pub(crate) const RIGHT_PRESSED: &str = "rows-right-press";
pub(crate) const SCENES: [&str; 10] = [
    ROWS,
    RAIL,
    OPENING,
    POINTED_AT,
    MORE,
    RIGHT_PRESSED,
    PALETTE,
    PALETTE_TYPED,
    SHORTCUTS,
    THEMES,
];
pub(crate) const OPENS_FOR: Duration = Duration::from_millis(35);
// Long enough for one look at the commands that run: those that read keys
// and wrote nothing since are drawn as waiting.
pub(crate) const LOOKED_AT_AFTER: Duration = Duration::from_millis(1_100);

const ON_THE_RAIL: Point = Point::new(24.0, 400.0);
// The seventh, whose command and branch are too long for a row.
const ON_A_ROW: Point = Point::new(120.0, 372.0);
// The first of the two buttons over that row.
const ON_ITS_MORE: Point = Point::new(190.0, 364.0);
const TYPED_IN_THE_PALETTE: &str = "pane";
// The third found.
const ON_A_CHOICE: Point = Point::new(500.0, 150.0);

const SERVES: Ran = Ran {
    line: "cargo run -- serve",
    printed: &["listening on http://127.0.0.1:8080"],
    ended: None,
};
const FAILS: Ran = Ran {
    line: "npm test",
    printed: &["2 passed, 1 failed"],
    ended: Some((1, 3_200)),
};
const FINISHES: Ran = Ran {
    line: "hugo --minify",
    printed: &["Total in 412 ms"],
    ended: Some((0, 412)),
};
const TESTS_LONG: Ran = Ran {
    line: "cargo test --workspace --release integrators::symplectic -- --nocapture",
    printed: &["running 212 tests"],
    ended: None,
};

// Two that set a title: Claude Code its session's, an editor its file's.
// Claude Code says what it is doing too, and here it has stopped to ask.
const CLAUDE: Ran = Ran {
    line: "claude",
    printed: &[
        "\x1b]0;\u{2733} Quotes left open\x07> read src/parser.rs",
        "\x1b]7501;state=blocked:kind=permission\x1b\\Allow this edit?",
    ],
    ended: None,
};
// One that rings for the person, as it does behind.
const RINGS: Ran = Ran {
    line: "make deploy",
    printed: &["Deploy to production? [y/N] \x07"],
    ended: None,
};
const EDITS: Ran = Ran {
    line: "nvim src/kepler.rs",
    printed: &["\x1b]2;kepler.rs - NVIM\x07fn period(axis: f64) -> f64 {"],
    ended: None,
};

fn after(session: Session, behind: &'static Ran, branch: &'static str) -> Session {
    Session {
        behind: wrote(&[(behind, Some(branch))]),
        ..session
    }
}

fn reading_keys(session: Session) -> Session {
    Session {
        reads_keys: true,
        ..session
    }
}

// In the order their tabs are opened.
pub(crate) fn sessions() -> Vec<Session> {
    let at_a_prompt = |folder, branch| session(folder, &[(&LIST, branch)]);
    vec![
        session(PROJECT, &[(&STATUS, Some(MAIN)), (&BUILD, Some(MAIN))]),
        session("/Users/someone/src/orbit-api", &[(&SERVES, Some(MAIN))]),
        reading_keys(session(PROJECT, &[(&CLAUDE, Some(FIX))])),
        reading_keys(session(
            "/Users/someone/src/orbit-simulation",
            &[(&EDITS, Some(MAIN))],
        )),
        after(
            at_a_prompt("/Users/someone/src/orbit-web", Some(FIX)),
            &FAILS,
            FIX,
        ),
        after(
            at_a_prompt("/Users/someone/src/field-notes", Some(MAIN)),
            &FINISHES,
            MAIN,
        ),
        session(
            "/Users/someone/src/orbit-simulation",
            &[(&TESTS_LONG, Some(LONG))],
        ),
        at_a_prompt("/Users/someone/Downloads", None),
        after(
            at_a_prompt(
                "/Users/someone/src/orbit-notebooks-for-the-spring-workshop",
                Some(MAIN),
            ),
            &RINGS,
            MAIN,
        ),
    ]
}

// The tabs opened, and the first brought to the front again: then what the
// rest came to behind it is heard of.
pub(crate) fn steps(scene: &str) -> Vec<Step> {
    let mut steps: Vec<Step> = (1..sessions().len())
        .map(|_| Step::Run(Action::NewTab))
        .chain([Step::Run(Action::NextTab), Step::HearOfAll])
        .collect();
    if scene == POINTED_AT {
        steps.push(Step::Give(Input::PointerMoved(ON_A_ROW)));
        return steps;
    }
    if scene == MORE || scene == RIGHT_PRESSED {
        let (at, button) = if scene == MORE {
            (ON_ITS_MORE, Button::Left)
        } else {
            (ON_A_ROW, Button::Right)
        };
        let press = Press::Pressed;
        steps.push(Step::Give(Input::PointerMoved(at)));
        steps.push(Step::Give(Input::Button { button, press }));
        return steps;
    }
    if scene == THEMES {
        steps.push(Step::Tell(News::Themes(Themes::built_in().listed().into())));
        steps.push(Step::Run(Action::PickTheme));
        let down = || Step::Give(Input::Key(named(NamedKey::ArrowDown)));
        steps.extend(std::iter::repeat_with(down).take(DOWN_THE_THEMES));
        return steps;
    }
    if scene == SHORTCUTS {
        steps.push(Step::Run(Action::ShowShortcuts));
        return steps;
    }
    if scene == PALETTE || scene == PALETTE_TYPED {
        steps.push(Step::Run(Action::CommandPalette));
        if scene == PALETTE_TYPED {
            let keys = TYPED_IN_THE_PALETTE
                .chars()
                .map(|key| typed(&key.to_string()));
            steps.extend(keys.map(|key| Step::Give(Input::Key(key))));
            steps.push(Step::Give(Input::PointerMoved(ON_A_CHOICE)));
        }
        return steps;
    }
    if scene != ROWS {
        steps.push(Step::Run(Action::SidebarRail));
    }
    if scene == OPENING {
        steps.push(Step::Give(Input::PointerMoved(ON_THE_RAIL)));
    }
    steps
}
