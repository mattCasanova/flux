//! One place acts on an `Action`.
//!
//! Every time shipped code in the app names a variant of `Action`
//! it either reads one (compares, matches, tests) or builds one (to
//! hand to the keymap, a menu or `run_action`). Reading is for the
//! functions named here; building is for the files named here.
//! Anything else is a fault. A variant of `Area`, an action as its
//! category's own (`Area::Tabs(own)`), is held to the same rule. See
//! `docs/architecture-rules.md`, rule 6.

use std::ops::Range;

use crate::arms;
use crate::known::{self, Found, Known, file, function, line};
use crate::scan::is_word;
use crate::source::SourceFile;

const READ: &str = "an `Action` is read";
const BUILT: &str = "an `Action` is built";
const RENAMED: &str = "`Action` under another name";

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

/// What the rule reads before a variant: `Action::` (a category's
/// own `Action` too, after its path: `tabs::Action::NewTab`), and
/// `Area::`, an action as its category's own.
const NAMED_AS: [&str; 2] = ["Action::", "Area::"];

/// Every variant of `Action` or `Area` the file's shipped code
/// names, in order, and whether it is read there (true) or built
/// (false).
fn mentions(file: &SourceFile) -> Vec<(usize, bool)> {
    let text = file.squeezed.text();
    let reading = reading_places(file);
    let places = NAMED_AS.iter().flat_map(|prefix| {
        let after = move |at: usize| (at, at + prefix.len());
        known::places(text, prefix).into_iter().map(after)
    });
    let mut found: Vec<(usize, bool)> = places
        .filter(|(at, _)| !file.in_tests(*at))
        .filter_map(|(at, end)| {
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
            is_variant(name).then_some((at, read))
        })
        .collect();
    found.sort_unstable();
    found
}

/// Either enum brought in under another name, or all its variants
/// brought in bare, in the file's shipped code.
fn renamings(file: &SourceFile) -> Vec<Found> {
    let needles = [
        "Action as",
        "Action::*",
        "Action::{",
        "Area as",
        "Area::*",
        "Area::{",
    ];
    known::uses(file, &needles, false)
        .into_iter()
        .map(|(at, _)| Found::at(file, at, RENAMED))
        .collect()
}

const KEYBOARD: &str = "crates/flux-app/src/app/keyboard.rs";
const MENU: &str = "crates/flux-app/src/menu.rs";

/// Where a variant of `Action` may be read (and built). The enum's
/// own methods in keys.rs say `Self::`, which this does not read.
/// A category's own `Action` (`tabs::Action::NewTab`) is read as
/// `Action` too, and so is `Area`.
const READERS: [Known; 11] = [
    function(
        KEYBOARD,
        "run_action",
        "`App::run_action`: the one place an action is acted on; it reads only the category (`Area`) and hands each category its own",
    ),
    function(
        KEYBOARD,
        "run_tab_action",
        "handed the Tabs actions by `App::run_action`, the one place an action is acted on",
    ),
    function(
        KEYBOARD,
        "run_pane_action",
        "handed the Panes actions by `App::run_action`, the one place an action is acted on",
    ),
    function(
        KEYBOARD,
        "run_block_action",
        "handed the Blocks actions by `App::run_action`, the one place an action is acted on",
    ),
    function(
        KEYBOARD,
        "run_edit_action",
        "handed the Edit actions by `App::run_action`, the one place an action is acted on",
    ),
    function(
        KEYBOARD,
        "run_scroll_action",
        "handed the Scroll actions by `App::run_action`, the one place an action is acted on",
    ),
    function(
        KEYBOARD,
        "run_view_action",
        "handed the View actions by `App::run_action`, the one place an action is acted on",
    ),
    function(
        KEYBOARD,
        "undo_or_redo",
        "handed both actions by `run_edit_action`; reads which of the two it was",
    ),
    function(
        MENU,
        "title",
        "only reads the action, to put `…` after four menu items",
    ),
    function(
        "crates/flux-app/src/app/settings.rs",
        "on_settings",
        "only reads the action, to say whether it has anything to act on with the settings page in front",
    ),
    function(
        "crates/flux-app/src/palette.rs",
        "results",
        "only reads the action, to leave the palette itself out of its own list",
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

/// What is wrong with how the files name `Action`.
fn faults(
    files: &[&SourceFile],
    readers: &[Known],
    builders: &[Known],
    same: &[Known],
) -> Vec<String> {
    let named = |read: bool| -> Vec<Found> {
        let all = files.iter().flat_map(|file| {
            let mentions = mentions(file).into_iter();
            mentions.map(move |(at, is_read)| {
                (
                    Found::at(file, at, if is_read { READ } else { BUILT }),
                    is_read,
                )
            })
        });
        all.filter(|(_, is_read)| *is_read == read)
            .map(|(found, _)| found)
            .collect()
    };
    let reads = named(true);
    // A reader may build as well; what it builds is not judged again.
    let builds: Vec<Found> = named(false)
        .into_iter()
        .filter(|found| !readers.iter().any(|reader| reader.covers(found)))
        .collect();
    let renamed: Vec<Found> = files.iter().flat_map(|file| renamings(file)).collect();
    let mut faults = known::faults(&reads, readers);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// How the code names `Action`: `r` for each read, `b` for each
    /// build, in order.
    fn kinds(text: &str) -> String {
        let file = SourceFile::of("crates/flux-app/src/a.rs", text);
        let kinds = mentions(&file).into_iter();
        kinds
            .map(|(_, read)| if read { 'r' } else { 'b' })
            .collect()
    }

    #[test]
    fn a_variant_is_read_in_a_pattern_or_a_comparison() {
        assert_eq!(
            kinds(
                "fn a(x: Action) {\n    match x {\n        Action::Copy | Action::Paste => copy(),\n        other => run(other),\n    }\n}\n"
            ),
            "rr"
        );
        assert_eq!(
            kinds(
                "fn a(x: Option<Action>) {\n    match x {\n        Some(Action::Copy) => {}\n        _ => {}\n    }\n}\n"
            ),
            "r"
        );
        assert_eq!(
            kinds("fn a(x: Action) { if x == Action::Copy { copy() } }\n"),
            "r"
        );
        assert_eq!(
            kinds("fn a(x: Action) { if Action::Copy != x { copy() } }\n"),
            "r"
        );
        assert_eq!(
            kinds("fn a(x: Action) { if let Action::Copy = x { copy() } }\n"),
            "r"
        );
        assert_eq!(
            kinds("fn a(x: Option<Action>) { let Some(Action::Copy) = x else { return }; }\n"),
            "r"
        );
        assert_eq!(
            kinds("fn a(x: Action) { if matches!(x, Action::Copy | Action::Paste) { copy() } }\n"),
            "rr"
        );
        assert_eq!(
            kinds("fn a(x: Action) { if ok && let Some(Action::Find) = pick(x) { find() } }\n"),
            "r"
        );
        // A category's own `Action` is an `Action` too.
        assert_eq!(
            kinds(
                "fn a(x: tabs::Action) {\n    match x {\n        tabs::Action::NewTab => new(),\n    }\n}\n"
            ),
            "r"
        );
        // So is `Area`, an action as its category's own.
        assert_eq!(
            kinds(
                "fn a(x: Action) {\n    match x.area() {\n        Area::Tabs(own) => tab(own),\n        Area::View(own) => view(own),\n    }\n}\n"
            ),
            "rr"
        );
        assert_eq!(
            kinds("fn a(x: Action) { if matches!(x.area(), Area::Tabs(_)) { tab() } }\n"),
            "r"
        );
    }

    #[test]
    fn a_variant_handed_on_is_built() {
        assert_eq!(kinds("fn a() -> Action { Action::Copy }\n"), "b");
        assert_eq!(
            kinds("fn a(app: &mut App) { let copy = Action::Copy; app.run_action(copy); }\n"),
            "b"
        );
        assert_eq!(
            kinds(
                "fn a(x: Kind) -> Action {\n    match x {\n        Kind::A => Action::Copy,\n    }\n}\n"
            ),
            "b"
        );
        assert_eq!(
            kinds("const ITEMS: [Entry; 2] = [Do(Action::Copy), Do(Action::Paste)];\n"),
            "bb"
        );
        assert_eq!(
            kinds("fn a(t: tabs::Action) -> Area { Area::Tabs(t) }\n"),
            "b"
        );
        assert_eq!(
            kinds(
                "fn a(x: Action) -> Area {\n    match x {\n        Action::NewTab => Area::Tabs(tabs::Action::NewTab),\n    }\n}\n"
            ),
            "rbb"
        );
    }

    #[test]
    fn what_is_not_a_variant_of_the_enum_is_not_counted() {
        assert_eq!(
            kinds("fn a() { for x in Action::ALL { Action::from_name(x.name()); } }\n"),
            ""
        );
        assert_eq!(
            kinds(
                "fn a(x: Mouse) {\n    match x {\n        Mouse::Action(a) => run(a),\n        MouseAction::Up => {}\n    }\n}\n"
            ),
            ""
        );
        assert_eq!(
            kinds("// Action::Copy\nfn a() { say(\"Action::Copy\") }\n"),
            ""
        );
        assert_eq!(
            kinds(
                "#[cfg(test)]\nmod tests {\n    fn a(x: Action) { assert!(x == Action::Copy); }\n}\n"
            ),
            ""
        );
    }

    fn judged(name: &str, text: &str) -> Vec<String> {
        let source = SourceFile::of(name, text);
        let readers = [function(
            "crates/flux-app/src/app/keyboard.rs",
            "run_action",
            "the one place",
        )];
        let builders = [file("crates/flux-app/src/menu.rs", "the menu's items")];
        // Only the exceptions this one file could use, so that none
        // is called stale.
        let here = |known: &[Known]| -> Vec<Known> {
            let known = known.iter().copied();
            known.filter(|known| known.file == name).collect()
        };
        faults(&[&source], &here(&readers), &here(&builders), &[])
    }

    #[test]
    fn a_read_is_for_the_named_function_not_its_file() {
        let acts = "impl App {\n    fn run_action(&mut self, x: Action) {\n        match x {\n            Action::Copy => self.copy(),\n        }\n    }\n}\n";
        assert_eq!(judged("crates/flux-app/src/app/keyboard.rs", acts), [""; 0]);
        let also = "impl App {\n    fn also(&mut self, x: Action) {\n        if x == Action::Paste { self.paste() }\n    }\n}\n";
        let beside = format!("{acts}{also}");
        assert_eq!(
            judged("crates/flux-app/src/app/keyboard.rs", &beside),
            [
                "crates/flux-app/src/app/keyboard.rs:10: an `Action` is read: if x == Action::Paste { self.paste() }"
            ]
        );
    }

    #[test]
    fn an_area_is_read_in_run_action() {
        let acts = "impl App {\n    fn run_action(&mut self, x: Action) -> bool {\n        match x.area() {\n            Area::Tabs(own) => self.run_tab_action(own),\n        }\n    }\n}\n";
        assert_eq!(judged("crates/flux-app/src/app/keyboard.rs", acts), [""; 0]);
    }

    #[test]
    fn an_area_read_anywhere_else_is_a_fault() {
        let elsewhere = "impl App {\n    fn click(&mut self, x: Action) -> bool {\n        match x.area() {\n            Area::Tabs(own) => self.run_tab_action(own),\n        }\n    }\n}\n";
        assert_eq!(
            judged("crates/flux-app/src/app/mouse.rs", elsewhere),
            [
                "crates/flux-app/src/app/mouse.rs:4: an `Action` is read: Area::Tabs(own) => self.run_tab_action(own),"
            ]
        );
    }

    #[test]
    fn a_file_that_builds_actions_may_not_read_one() {
        let builds = "fn items() -> Vec<Action> { vec![Action::Copy, Action::Paste] }\n";
        assert_eq!(judged("crates/flux-app/src/menu.rs", builds), [""; 0]);
        let reads = "fn items() -> Vec<Action> { vec![Action::Copy] }\nfn pick(x: Action) { if matches!(x, Action::Copy) { copy() } }\n";
        assert_eq!(
            judged("crates/flux-app/src/menu.rs", reads),
            [
                "crates/flux-app/src/menu.rs:2: an `Action` is read: fn pick(x: Action) { if matches!(x, Action::Copy) { copy() } }"
            ]
        );
        assert_eq!(
            judged(
                "crates/flux-app/src/app/mouse.rs",
                "fn click(app: &mut App) { app.run_action(Action::Copy); }\n"
            ),
            [
                "crates/flux-app/src/app/mouse.rs:1: an `Action` is built: fn click(app: &mut App) { app.run_action(Action::Copy); }"
            ]
        );
    }

    #[test]
    fn the_enum_under_another_name_is_found() {
        let found = |text: &str| judged("crates/flux-app/src/app/mouse.rs", text).len();
        assert_eq!(found("use crate::keys::Action as A;\n"), 1);
        assert_eq!(found("use crate::keys::Action::*;\n"), 1);
        assert_eq!(found("use crate::keys::Action::{Copy, Paste};\n"), 1);
        assert_eq!(found("use crate::keys::Action;\n"), 0);
        assert_eq!(found("use crate::keys::Area as A;\n"), 1);
        assert_eq!(found("use crate::keys::Area::*;\n"), 1);
        assert_eq!(found("use crate::keys::Area::{Tabs, View};\n"), 1);
        assert_eq!(found("use crate::keys::{Action, Area};\n"), 0);
    }
}
