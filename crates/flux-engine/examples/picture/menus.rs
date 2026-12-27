use flux_complete::{Candidate, Found, Kind, Look};
use flux_engine::{CompletionAsked, CompletionFound, DetailAsked, DetailFound, News};
use flux_input::{Button, Input, NamedKey, Press};
use flux_keys::Action;
use flux_lookup::{Entry, What};
use flux_math::Point;
use flux_testscene::{named, typed};

use crate::Step;
use crate::headers::{self, BOX, BOX_PANES, Session};

// The menu a Tab opens where several names fit: files and folders at a path
// half typed, a repository's branches, and in the right one of two panes at a
// word near its edge. Each is there with tall lines too.
const MENU: &str = "menu";
const BRANCHES: &str = "menu-branches";
const PANES: &str = "menu-panes";
// The one a press on the folder of the strip at the window's foot opens.
const FOLDERS: &str = "menu-folders";
pub(crate) const SCENES: [&str; 4] = [MENU, BRANCHES, PANES, FOLDERS];
// In the default window, 1200 by 800: ten points into the strip's first
// button.
const ON_THE_FOLDER: Point = Point::new(250.0, 777.0);
const CHANGED_AGO: u64 = 6 * 86_400;

const FILES: [(&str, Kind); 19] = [
    ("bodies", Kind::Folder),
    ("integrators", Kind::Folder),
    ("bench.rs", Kind::File),
    ("body.rs", Kind::File),
    ("bodies.toml", Kind::File),
    (
        "barycenter-of-two-bodies-that-turn-about-each-other.rs",
        Kind::File,
    ),
    ("buffer.rs", Kind::File),
    ("bounds.rs", Kind::File),
    ("batch.rs", Kind::File),
    ("bisect.rs", Kind::File),
    ("bulge.rs", Kind::File),
    ("bias.rs", Kind::File),
    ("binary.rs", Kind::File),
    ("brent.rs", Kind::File),
    ("Belt.md", Kind::File),
    ("beta.rs", Kind::File),
    ("build", LINK),
    ("base.sock", Kind::Other),
    ("main.rs", Kind::File),
];
const LINK: Kind = Kind::Link {
    is_to_a_folder: true,
};
const OTHER: Kind = Kind::Branch { is_current: false };
const NAMES: [(&str, Kind); 5] = [
    ("feat/orbits-by-name", OTHER),
    ("feat/two-bodies", OTHER),
    ("fix/a-quote-left-open", OTHER),
    ("fix/quotes", Kind::Branch { is_current: true }),
    ("main", OTHER),
];

pub(crate) fn sessions(scene: &str) -> Vec<Session> {
    headers::sessions(if scene == PANES { BOX_PANES } else { BOX })
}

pub(crate) fn steps(scene: &str) -> Vec<Step> {
    let key = |key| Step::Give(Input::Key(named(key)));
    if scene == FOLDERS {
        let press = Input::Button {
            button: Button::Left,
            press: Press::Pressed,
        };
        let pressed = [Input::PointerMoved(ON_THE_FOLDER), press].map(Step::Give);
        return pressed.into_iter().chain([Step::Answer]).collect();
    }
    let (first, line) = match scene {
        BRANCHES => (None, "git switch f"),
        PANES => (
            Some(Step::Run(Action::SplitRight)),
            "cp ../notes.md crates/simulation/b",
        ),
        _ => (None, "cargo fmt -- src/b"),
    };
    let typed = line
        .chars()
        .map(|character| Step::Give(Input::Key(typed(&character.to_string()))));
    first
        .into_iter()
        .chain(typed)
        .chain([key(NamedKey::Tab), Step::Answer])
        .chain([key(NamedKey::ArrowDown), key(NamedKey::ArrowDown)])
        .collect()
}

// Made up: no disk is asked.
pub(crate) fn answer(scene: &str, asked: &CompletionAsked) -> News {
    // One long name would have the menu as wide as its pane.
    let is_said = |name: &str| !scene.starts_with(PANES) || name.len() < 20;
    let of = |all: &[(&str, Kind)]| {
        let candidates = all.iter();
        candidates
            .filter(|(name, _)| is_said(name))
            .filter_map(|(name, kind)| Candidate::of(name.as_bytes(), *kind))
            .collect()
    };
    let candidates = match asked.look {
        Look::Branches(_) => of(&NAMES),
        Look::Folder(_) | Look::Nowhere | Look::Names => of(&FILES),
    };
    News::Completion(CompletionFound {
        asked: asked.clone(),
        found: Some(Found::new(asked.look.clone(), candidates, false)),
    })
}

// Made up as the names are: what each is on a disk that is not there, last
// changed six days before the day the pictures are drawn on.
pub(crate) fn looked_at(asked: DetailAsked) -> News {
    let name = asked.path.file_name().and_then(|name| name.to_str());
    let kind = FILES.iter().find(|(its, _)| Some(*its) == name);
    let (what, mode) = match kind.map(|(_, kind)| *kind) {
        Some(Kind::Folder) => (What::Folder { items: Some(20) }, 0o755),
        Some(Kind::Link { .. }) => {
            let to = Some("target/debug".to_owned());
            (What::Link { to }, 0o755)
        }
        Some(Kind::Other) => (What::Other, 0o600),
        Some(Kind::File | Kind::Branch { .. } | Kind::Command) | None => {
            (What::File { bytes: 4_210 }, 0o644)
        }
    };
    let entry = Entry::There {
        what,
        changed: Some(crate::TODAY - CHANGED_AGO),
        mode,
    };
    News::Detail(DetailFound { asked, entry })
}
