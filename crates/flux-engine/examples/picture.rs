// Draws the app itself with no window and writes it as a PNG, so what
// Flux looks like can be seen, by a person or an agent, without
// running it or recording the screen. Nothing of the person's is
// read: the settings are the defaults, the theme and the keys the
// built-in ones, and the home folder a made-up one.
//
//     cargo run -p flux-engine --example picture -- target/pictures/tabs.png tabs

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use flux_config::{Config, WriteError};
use flux_engine::{Handed, News, NotSaved, State, StateStart, TestCards, WindowShape};
use flux_font::TerminalFace;
use flux_input::{Button, Composing, Input, Press};
use flux_keys::{Action, Keymap};
use flux_math::num::whole_pixels;
use flux_math::{PixelSize, Point, Scale};
use flux_renderer::Renderer;
use flux_testscene::{HOME, TERMINAL_FONT, typed};
use flux_theme::{DEFAULT_THEME, Themes};

// A Retina screen's, so the picture is as sharp as the window there.
const SCALE: Scale = Scale(2.0);
// A Mac's: its three buttons cover the title bar's first 78 points.
// No window is here to draw them, so that much of the bar is empty.
const BUTTONS_WIDTH: f32 = 78.0;
const DEFAULT_SCENE: &str = "start";
// In the default window, with the sidebar as the settings start it.
const ON_THE_SEARCH_FIELD: Point = Point::new(100.0, 51.0);

enum Step {
    Run(Action),
    Give(Input),
    Tell(News),
}

fn scenes() -> Vec<(&'static str, Vec<Step>)> {
    vec![
        (DEFAULT_SCENE, vec![]),
        (
            "tabs",
            vec![
                Step::Run(Action::NewTab),
                Step::Run(Action::NewTab),
                Step::Run(Action::PrevTab),
            ],
        ),
        (
            "panes",
            vec![Step::Run(Action::SplitRight), Step::Run(Action::SplitDown)],
        ),
        // The third is refused: in the default window the pane in
        // focus is by then too narrow to halve.
        (
            "notice",
            vec![
                Step::Run(Action::SplitRight),
                Step::Run(Action::SplitRight),
                Step::Run(Action::SplitRight),
            ],
        ),
        // What the thread that writes the settings file tells when
        // the file is one it may not change.
        (
            "save-failed",
            vec![Step::Tell(News::NotSaved(NotSaved {
                changes: "[sidebar] width = 300".to_owned(),
                cause: WriteError::ReadOnly,
            }))],
        ),
        // An input method at work in the search field, as none can
        // be pressed here: two letters typed, then four being
        // composed, of which it marks the last two.
        (
            "composing",
            vec![
                Step::Give(Input::PointerMoved(ON_THE_SEARCH_FIELD)),
                Step::Give(Input::Button {
                    button: Button::Left,
                    press: Press::Pressed,
                }),
                Step::Give(Input::Key(typed("f"))),
                Step::Give(Input::Key(typed("l"))),
                Step::Give(Input::Composing(Composing {
                    text: "にほんご".to_owned(),
                    marked: Some(6..12),
                })),
            ],
        ),
    ]
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(path) = args.next().map(PathBuf::from) else {
        say("usage: cargo run -p flux-engine --example picture -- <file.png> [scene]");
        return ExitCode::FAILURE;
    };
    let scene = args.next().map_or_else(
        || DEFAULT_SCENE.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    match picture(&path, &scene) {
        Ok(()) => {
            say(&format!("wrote {}", path.display()));
            ExitCode::SUCCESS
        }
        Err(error) => {
            let mut links = vec![error.to_string()];
            let mut cause = error.source();
            while let Some(link) = cause {
                links.push(link.to_string());
                cause = link.source();
            }
            say(&format!("no picture: {}", links.join(": ")));
            ExitCode::FAILURE
        }
    }
}

fn picture(path: &Path, scene: &str) -> Result<(), Box<dyn Error>> {
    let steps = steps_of(scene)?;
    let config = Config::default();
    let size = config.window.size;
    let pixels = PixelSize {
        width: whole_pixels(SCALE.pixels(size.width)),
        height: whole_pixels(SCALE.pixels(size.height)),
    };
    let terminal = TerminalFace {
        family: &config.font.family,
        line_spacing: config.font.line_height,
    };
    let mut renderer = Renderer::headless(pixels, SCALE, terminal)?;
    // One moment for every step and for the draw, so a notice a step
    // put up is still showing in the picture.
    let handed = Handed {
        text: &renderer,
        now: Instant::now(),
    };
    let mut state = State::new(
        StateStart {
            window: WindowShape {
                size,
                buttons_width: BUTTONS_WIDTH,
            },
            keymap: Keymap::defaults(),
            home: Some(PathBuf::from(HOME)),
            theme: Themes::built_in().load(DEFAULT_THEME)?.theme,
            sidebar: config.sidebar,
            padding: config.window.padding,
            // The default settings' text, as the face above is.
            terminal: TERMINAL_FONT,
            shells: Box::new(TestCards),
        },
        handed.text,
    );
    for step in steps {
        match step {
            Step::Run(action) => state.run(action, handed),
            Step::Give(input) => {
                let _changed = state.input(input, handed);
            }
            Step::Tell(news) => {
                let _changed = state.hear(news, handed);
            }
        }
    }
    let list = state.draw_list(handed);
    let frame = renderer.capture(state.theme().background, &list)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    frame.write_png(path)?;
    Ok(())
}

fn steps_of(scene: &str) -> Result<Vec<Step>, Box<dyn Error>> {
    let scenes = scenes();
    let known: Vec<&str> = scenes.iter().map(|&(name, _)| name).collect();
    scenes
        .into_iter()
        .find(|&(name, _)| name == scene)
        .map(|(_, steps)| steps)
        .ok_or_else(|| {
            format!(
                "no scene called \"{scene}\" (there are: {})",
                known.join(", ")
            )
            .into()
        })
}

#[expect(
    clippy::print_stderr,
    reason = "a command-line tool reports on the terminal it was run from"
)]
fn say(message: &str) {
    eprintln!("{message}");
}
