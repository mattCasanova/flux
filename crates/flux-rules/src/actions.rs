//! One place acts on an `Action`.
//!
//! Every time shipped code in the app names a variant of `Action`
//! it either reads one (compares, matches, tests) or builds one (to
//! hand to the keymap, a menu or `run_action`). Reading is for the
//! functions named here; building is for the files named here.
//! Anything else is a fault. A variant of `Area`, an action as its
//! category's own (`Area::Tabs(own)`), is held to the same rule, and
//! each reader is named with the one of the two it may read. See
//! `docs/architecture-rules.md`, rule 6.

use std::ops::Range;

use crate::arms;
use crate::known::{self, Found, Known, file, function, line};
use crate::scan::is_word;
use crate::source::SourceFile;

#[cfg(test)]
mod tests;

const RENAMED: &str = "`Action` or `Area` under another name";

/// The two names an action is read and built under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Named {
    /// `Action`, a category's own `Action` too, after its path
    /// (`tabs::Action::NewTab`).
    Action,
    /// `Area`, an action as its category's own (`Area::Tabs(own)`).
    Area,
}

impl Named {
    const BOTH: [Self; 2] = [Self::Action, Self::Area];

    /// The enum's name as written.
    const fn word(self) -> &'static str {
        match self {
            Self::Action => "Action",
            Self::Area => "Area",
        }
    }

    /// What a read (true) or a build (false) of it is called.
    const fn said(self, read: bool) -> &'static str {
        match (self, read) {
            (Self::Action, true) => "an `Action` is read",
            (Self::Action, false) => "an `Action` is built",
            (Self::Area, true) => "an `Area` is read",
            (Self::Area, false) => "an `Area` is built",
        }
    }
}

/// One place the file's shipped code names a variant of `Action` or
/// `Area`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Mention {
    at: usize,
    named: Named,
    /// Read there (matched, compared, tested), not built.
    read: bool,
    /// Brought in under another name: `use …::Area::Tabs as T`.
    renamed: bool,
}

/// Whether `name` is written as a variant (`CopyBlock`), not as a
/// constant (`ALL`) or a function (`from_name`).
fn is_variant(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
        && name.contains(|c: char| c.is_ascii_lowercase())
}

/// Whether the place `at` is in the pattern of a `let` (`if let`,
/// `let … else`): after a `let` with no `=` yet.
fn in_let_pattern(text: &str, at: usize) -> bool {
    let head = arms::head(text, at);
    let after_let = known::places(head, "let")
        .last()
        .and_then(|start| head.get(*start..));
    after_let.is_some_and(|pattern| !pattern.contains('='))
}

/// The parts of the code where naming a variant reads it: the
/// patterns of match arms, and the insides of `matches!(…)`.
fn reading_places(file: &SourceFile) -> Vec<Range<usize>> {
    let code = &file.squeezed;
    let found = arms::matches(code);
    let patterns = found
        .iter()
        .flat_map(|found| &found.arms)
        .map(|arm| arm.pattern.clone());
    let tests = known::places(code.text(), "matches!(")
        .into_iter()
        .filter_map(|at| {
            let open = at + "matches!".len();
            Some(open..code.closing(open)?)
        });
    patterns.chain(tests).collect()
}

/// Every variant of `Action` or `Area` the file's shipped code
/// names, in order: `Action::` (after any path) or `Area::`, then a
/// variant.
fn mentions(file: &SourceFile) -> Vec<Mention> {
    let text = file.squeezed.text();
    let reading = reading_places(file);
    let places = Named::BOTH.into_iter().flat_map(|named| {
        let prefix = format!("{}::", named.word());
        let end = prefix.len();
        let found = known::places(text, &prefix).into_iter();
        found.map(move |at| (at, named, at + end))
    });
    let mut found: Vec<Mention> = places
        .filter(|(at, _, _)| !file.in_tests(*at))
        .filter_map(|(at, named, end)| {
            let after = text.get(end..)?;
            let name = after.split(|c: char| !is_word(c)).next()?;
            let rest = after.get(name.len()..)?;
            let before = text.get(..at)?;
            let compared = ["==", "!="]
                .iter()
                .any(|op| before.ends_with(op) || rest.starts_with(op));
            let read = compared
                || reading.iter().any(|place| place.contains(&at))
                || in_let_pattern(text, at);
            let renamed = rest.starts_with(" as ");
            is_variant(name).then_some(Mention {
                at,
                named,
                read,
                renamed,
            })
        })
        .collect();
    found.sort_unstable();
    found
}

/// Each `type` the file's shipped code gives either enum as another
/// name: `type A = Area;`, `type B = crate::keys::Action;`.
fn aliases(file: &SourceFile) -> Vec<usize> {
    let text = file.squeezed.text();
    let names = |at: &usize| {
        let statement = text.get(*at..).and_then(|rest| rest.split(';').next());
        let last = statement.and_then(|statement| statement.rsplit(['=', ':']).next());
        last.is_some_and(|last| Named::BOTH.iter().any(|named| named.word() == last))
    };
    let types = known::uses(file, &["type"], false).into_iter();
    types.map(|(at, _)| at).filter(names).collect()
}

/// Either enum under another name (`Area as`, a `type`), one of its
/// variants under another name (`Area::Tabs as`), or all its
/// variants brought in bare, in the file's shipped code, which names
/// variants at `mentions`.
fn renamings(file: &SourceFile, mentions: &[Mention]) -> Vec<Found> {
    let needles: Vec<String> = Named::BOTH
        .iter()
        .flat_map(|named| {
            let word = named.word();
            [
                format!("{word} as"),
                format!("{word}::*"),
                format!("{word}::{{"),
            ]
        })
        .collect();
    let needles: Vec<&str> = needles.iter().map(String::as_str).collect();
    let whole = known::uses(file, &needles, false)
        .into_iter()
        .map(|(at, _)| at);
    let variants = mentions
        .iter()
        .filter(|mention| mention.renamed)
        .map(|mention| mention.at);
    let mut found: Vec<usize> = whole.chain(variants).chain(aliases(file)).collect();
    found.sort_unstable();
    found
        .into_iter()
        .map(|at| Found::at(file, at, RENAMED))
        .collect()
}

const KEYBOARD: &str = "crates/flux-app/src/app/keyboard.rs";
const MENU: &str = "crates/flux-app/src/menu.rs";
const SURFACE_KEYS: &str = "crates/flux-app/src/app/surface/keys.rs";

/// Where a variant may be read (and built), each with the one name it
/// may read: `run_action` reads `Area` and no `Action`, every other
/// reader `Action` and no `Area`. The enum's own methods in keys.rs
/// say `Self::`, which this does not read.
const READERS: [(Named, Known); 14] = [
    (
        Named::Area,
        function(
            KEYBOARD,
            "run_action",
            "`App::run_action`: the one place an action is acted on; it reads only the category (`Area`) and hands each category its own",
        ),
    ),
    (
        Named::Action,
        function(
            KEYBOARD,
            "run_tab_action",
            "handed the Tabs actions by `App::run_action`, the one place an action is acted on",
        ),
    ),
    (
        Named::Action,
        function(
            KEYBOARD,
            "run_group_action",
            "handed the Groups actions by `App::run_action`, the one place an action is acted on",
        ),
    ),
    (
        Named::Action,
        function(
            KEYBOARD,
            "run_pane_action",
            "handed the Panes actions by `App::run_action`, the one place an action is acted on",
        ),
    ),
    (
        Named::Action,
        function(
            KEYBOARD,
            "run_block_action",
            "handed the Blocks actions by `App::run_action`, the one place an action is acted on",
        ),
    ),
    (
        Named::Action,
        function(
            KEYBOARD,
            "run_edit_action",
            "handed the Edit actions by `App::run_action`, the one place an action is acted on",
        ),
    ),
    (
        Named::Action,
        function(
            KEYBOARD,
            "run_scroll_action",
            "handed the Scroll actions by `App::run_action`, the one place an action is acted on",
        ),
    ),
    (
        Named::Action,
        function(
            KEYBOARD,
            "run_view_action",
            "handed the View actions by `App::run_action`, the one place an action is acted on",
        ),
    ),
    (
        Named::Action,
        function(
            KEYBOARD,
            "undo_or_redo",
            "handed both actions by `run_edit_action`; reads which of the two it was",
        ),
    ),
    (
        Named::Action,
        function(
            MENU,
            "title",
            "only reads the action, to put `…` after four menu items",
        ),
    ),
    (
        Named::Action,
        function(
            "crates/flux-app/src/app/settings.rs",
            "on_settings",
            "only reads the action, to say whether it has anything to act on with the settings page in front",
        ),
    ),
    (
        Named::Area,
        function(
            SURFACE_KEYS,
            "on_surface",
            "only reads the category (`action.area()`), to say whether the action has anything to act on with a surface in focus",
        ),
    ),
    (
        Named::Action,
        function(
            SURFACE_KEYS,
            "on_surface",
            "only reads the categories' own actions, in the same match as their category, to say whether the action has anything to act on with a surface in focus",
        ),
    ),
    (
        Named::Action,
        function(
            "crates/flux-app/src/palette.rs",
            "results",
            "only reads the action, to leave the palette itself out of its own list",
        ),
    ),
];

/// Where a variant of `Action` may be built and never read: it is
/// handed on, to a menu, the palette or `run_action`.
const BUILDERS: [Known; 4] = [
    file(MENU, "the menu bar's items, each an action to run"),
    file(
        "crates/flux-app/src/keys/defaults.rs",
        "the default chord of each action",
    ),
    function(
        "crates/flux-app/src/palette.rs",
        "cheat_sheet",
        "names the palette's own action, to show its chord in the cheat sheet's footer",
    ),
    function(
        "crates/flux-app/src/settings/control.rs",
        "pressed",
        "three settings rows run an action when picked; it is handed back as `Outcome::Run`",
    ),
];

/// `Entry::Action` is a variant of the menu's own enum that happens
/// to share the name; it is shortened to `Do` where menus are
/// listed.
const SAME_NAME: [Known; 2] = [
    line(
        MENU,
        "use Entry::{Action as Do,",
        "the menu entry `Entry::Action`, not the enum `Action`, shortened where a menu is listed",
    )
    .times(5),
    line(
        MENU,
        "use Entry::Action as Do;",
        "the menu entry `Entry::Action`, not the enum `Action`, shortened where a menu is listed",
    ),
];

/// What is wrong with how the files name `Action` and `Area`. Each
/// reader may read the one name it is listed with.
fn faults(
    files: &[&SourceFile],
    readers: &[(Named, Known)],
    builders: &[Known],
    same: &[Known],
) -> Vec<String> {
    // Each file is scanned once; reads, builds and renamings are
    // told apart from what the scan found.
    let scanned: Vec<(&SourceFile, Vec<Mention>)> =
        files.iter().map(|file| (*file, mentions(file))).collect();
    let named = |keep: &dyn Fn(&Mention) -> bool| -> Vec<Found> {
        let all = scanned.iter().flat_map(|(file, mentions)| {
            let kept = mentions.iter().filter(|mention| keep(mention));
            kept.map(move |mention| Found::at(file, mention.at, mention.named.said(mention.read)))
        });
        all.collect()
    };
    let mut faults = Vec::new();
    for name in Named::BOTH {
        let reads = named(&|mention| mention.read && mention.named == name);
        let may: Vec<Known> = readers
            .iter()
            .filter(|(may, _)| *may == name)
            .map(|(_, reader)| *reader)
            .collect();
        faults.extend(known::faults(&reads, &may));
    }
    // A reader may build as well; what it builds is not judged again.
    let builds: Vec<Found> = named(&|mention| !mention.read)
        .into_iter()
        .filter(|found| !readers.iter().any(|(_, reader)| reader.covers(found)))
        .collect();
    let renamed: Vec<Found> = scanned
        .iter()
        .flat_map(|(file, mentions)| renamings(file, mentions))
        .collect();
    faults.extend(known::faults(&builds, builders));
    faults.extend(known::faults(&renamed, same));
    faults
}

/// Rule 6. One place acts on an `Action`: `App::run_action`, which
/// hands each category of actions to one function of its own.
#[test]
fn one_place_acts_on_an_action() {
    let files: Vec<&SourceFile> = known::flux_files()
        .filter(|file| file.name.starts_with("crates/flux-app/"))
        .collect();
    let faults = faults(&files, &READERS, &BUILDERS, &SAME_NAME);
    assert!(
        faults.is_empty(),
        "an `Action` is acted on in `App::run_action` only (call it, or ask the action a question in keys.rs):\n{}",
        faults.join("\n")
    );
}
