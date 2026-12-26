use std::fmt::Debug;

use flux_color::Color;
use flux_theme::{Slot, Theme};

use crate::constants::NO_THEME_WRITER;
use crate::handed::Handed;
use crate::news::News;
use crate::router::Router;

// What the engine asks of the themes folder: a trait, so the router's
// rule is tested with a stand-in that only notes what it was asked. A
// theme's file is written on a thread of its own, as any file is.
pub trait ThemeFiles: Debug {
    // False where no word of a color will come back: nothing writes it.
    fn ask(&self, job: ThemeJob) -> bool;
}

#[derive(Clone, Debug, PartialEq)]
pub enum ThemeJob {
    Color(ColorAsked),
    // A copy made for a color a moment ago, by its name, that cannot be
    // used after all.
    Discard(String),
}

// A color to set in the theme the window is on: in its file where it is
// the person's own, and in a copy where it ships with Flux
// (`flux_theme::Themes::set_color`).
#[derive(Clone, Debug, PartialEq)]
pub struct ColorAsked {
    // As the settings file names it. None is Flux's own.
    pub theme: Option<String>,
    pub slot: Slot,
    pub color: Color,
}

// What became of a color asked for.
#[derive(Debug)]
pub struct Colored {
    pub asked: ColorAsked,
    // Or why it was not set, in words for a notice.
    pub result: Result<ColoredTheme, String>,
}

// The theme a color was set in, read again from its file: a color a theme
// leaves out follows one it sets, so one color set may change others.
#[derive(Clone, Debug, PartialEq)]
pub struct ColoredTheme {
    pub name: String,
    pub title: String,
    pub theme: Box<Theme>,
    // A file made for the color, which the settings file does not name
    // yet.
    pub is_a_copy: bool,
}

// What the router asked of the themes folder is handed on. A color that
// nothing will write is told to the router as one that was not set, in
// place of the word that will not come, and the router may then ask for
// the next: so until it asks for no more. True when what is drawn
// changed.
pub(crate) fn hand_on(
    files: Option<&dyn ThemeFiles>,
    router: &mut Router,
    handed: Handed<'_>,
) -> bool {
    let mut changed = false;
    loop {
        let jobs = router.asked_of_the_themes();
        if jobs.is_empty() {
            return changed;
        }
        for job in jobs {
            if files.is_some_and(|files| files.ask(job.clone())) {
                continue;
            }
            match job {
                ThemeJob::Color(asked) => {
                    let result = Err(NO_THEME_WRITER.to_owned());
                    changed |= router.hear(News::Colored(Colored { asked, result }), handed);
                }
                ThemeJob::Discard(_) => {
                    log::warn!("a copy of a theme that is not used is left in the themes folder");
                }
            }
        }
    }
}
