use flux_complete::{Candidate, Found, Kind, Look};
use flux_engine::{CompletionAsked, CompletionFound, News};
use flux_input::{Input, NamedKey};
use flux_keys::Action;
use flux_testscene::{named, typed};

use crate::Step;
use crate::headers::{self, BOX, BOX_PANES, Session};

// The menu a Tab opens where several names fit: files and folders at a path
// half typed, a repository's branches, and in the right one of two panes at a
// word near its edge. Each is there with tall lines too.
const MENU: &str = "menu";
const BRANCHES: &str = "menu-branches";
const PANES: &str = "menu-panes";
pub(crate) const SCENES: [&str; 3] = [MENU, BRANCHES, PANES];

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
