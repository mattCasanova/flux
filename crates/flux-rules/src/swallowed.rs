//! An error in hand is looked at: logged, wrapped or returned.
//!
//! Three kinds of place drop one without a word: a closure handed
//! the error, an arm or an `if let` that takes it, and a send whose
//! result is thrown away. Shipped code may hold none of them
//! outside the list below. See `docs/architecture-rules.md`,
//! "Swallowed errors".

use std::ops::Range;

use crate::arms::{self, Arm};
use crate::known::{self, Found, Known, line};
use crate::scan::is_word;
use crate::source::SourceFile;

mod sends;
#[cfg(test)]
mod tests;

/// The log macros, by level.
const LEVELS: [&str; 5] = ["error", "warn", "info", "debug", "trace"];

/// How one file can be seen to look at an error.
pub(crate) struct Looks<'a> {
    file: &'a SourceFile,
    /// The log macros the file brings in to write bare: `warn` of
    /// `use log::warn;`, all five of `use log::*;`.
    bare: Vec<&'static str>,
}

impl<'a> Looks<'a> {
    pub(crate) fn of(file: &'a SourceFile) -> Self {
        let text = file.squeezed.text();
        let imports: Vec<&str> = known::places(text, "use log::")
            .into_iter()
            .filter_map(|at| text.get(at..)?.split(';').next())
            .collect();
        let brought = |level: &&str| {
            let named =
                |import: &&str| import.contains('*') || !known::places(import, level).is_empty();
            imports.iter().any(named)
        };
        Self {
            file,
            bare: LEVELS.into_iter().filter(|level| brought(level)).collect(),
        }
    }

    /// Whether the code writes to the log, at any level: `log::warn!`
    /// or, where the file brought it in, a bare `warn!`.
    pub(crate) fn logs(&self, code: &str) -> bool {
        let bare = |level: &&str| !known::places(code, &format!("{level}!(")).is_empty();
        !known::places(code, "log::").is_empty() || self.bare.iter().any(bare)
    }

    /// Whether the code at `within` does something with `name`:
    /// names it, other than to drop it (`drop(e)`, `let _ = e;`), or
    /// names it in a string (`"{e}"`).
    fn uses(&self, within: &Range<usize>, name: &str) -> bool {
        let code = self.file.squeezed.slice(within.clone());
        let thrown = |at: &usize| {
            let before = code.get(..*at).unwrap_or("");
            let after = code.get(at + name.len()..).unwrap_or("");
            let dropped = before.ends_with("drop(") && after.starts_with(')');
            let unbound = before.ends_with("_=") && after.starts_with(';');
            dropped || unbound
        };
        let named = known::places(code, name);
        named.iter().any(|at| !thrown(at)) || arms::named_in_a_string(self.file, within, name)
    }

    /// Whether the error bound as `name` is looked at in the code at
    /// `within`: used, or at least said in the log.
    fn looks(&self, within: &Range<usize>, name: &str) -> bool {
        let used = !is_dropped(name) && self.uses(within, name);
        used || self.logs(self.file.squeezed.slice(within.clone()))
    }
}

/// Whether `name` is a name that is never read: `_` or `_x`.
pub(crate) fn is_dropped(name: &str) -> bool {
    name.starts_with('_') && name.chars().all(is_word)
}

/// Whether `name` is one plain name, read or not: `e`, `_`, `_err`.
fn is_binding(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(is_word)
        && !name.starts_with(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// The methods handed something that takes the error.
const TAKE_THE_ERROR: [&str; 5] = [
    ".unwrap_or_else(",
    ".or_else(",
    ".map_err(",
    ".ok_or_else(",
    ".map_or_else(",
];

/// Why the call whose arguments are at `args` drops its error, if
/// it does: handed `drop`, or a closure that names the error `_`,
/// or one that names it and never says the name again, and logs
/// nothing.
fn closure_fault(looks: &Looks<'_>, args: &Range<usize>) -> Option<&'static str> {
    let call = looks.file.squeezed.slice(args.clone());
    if call == "drop" || call.ends_with("::drop") {
        return Some("an error handed to `drop`");
    }
    let closure = call.strip_prefix("move").unwrap_or(call).trim_start();
    let (takes, body) = closure.strip_prefix('|')?.split_once('|')?;
    let name = takes.split([':', ',']).next().unwrap_or("");
    let name = name.strip_prefix("mut ").unwrap_or(name);
    let body = args.end - body.len()..args.end;
    if !is_binding(name) || looks.looks(&body, name) {
        return None;
    }
    Some(if is_dropped(name) {
        "an error named `_` in a closure, and nothing logged"
    } else {
        "an error a closure takes and never uses, and nothing logged"
    })
}

/// (a) The closures in the file's shipped code that are handed an
/// error and drop it: `.map_err(|_| Other)`, `.map_err(drop)`.
fn dropped_in_closures(file: &SourceFile) -> Vec<Found> {
    let code = &file.squeezed;
    let looks = Looks::of(file);
    let mut found: Vec<(usize, &str)> = TAKE_THE_ERROR
        .iter()
        .flat_map(|method| {
            let calls = code.text().match_indices(method);
            calls.map(|(at, _)| at + method.len() - 1)
        })
        .filter(|open| !file.in_tests(*open))
        .filter_map(|open| {
            let close = code.closing(open)?;
            Some((open, closure_fault(&looks, &(open + 1..close))?))
        })
        .collect();
    found.sort_unstable();
    found
        .into_iter()
        .map(|(at, what)| Found::at(file, at, what))
        .collect()
}

/// What an `Err(…)` alternative binds, if it takes any error at
/// all: `_` for `Err(_)` and `Err(..)`, the name for `Err(e)`.
/// `None` for one that picks out an error (`Err(Kind::NotFound)`).
fn any_error(alternative: &str) -> Option<&str> {
    let inside = alternative.strip_prefix("Err(")?.strip_suffix(')')?;
    let name = inside.strip_prefix("ref ").unwrap_or(inside);
    let name = name.strip_prefix("mut ").unwrap_or(name);
    match name {
        ".." => Some("_"),
        _ if is_binding(name) => Some(name),
        _ => None,
    }
}

/// Whether the arm takes any error (`Err(_)`, `Err(e)`) and does
/// not look at it. The guard counts as a look.
fn arm_drops(looks: &Looks<'_>, arm: &Arm) -> bool {
    let code = &looks.file.squeezed;
    let (pattern, guard) = arms::guard_off(code.slice(arm.pattern.clone()));
    let alternatives = arms::alternatives(pattern);
    let mut errors = alternatives.iter().filter_map(|one| any_error(one));
    errors.any(|name| {
        let in_guard = !is_dropped(name) && !known::places(guard, name).is_empty();
        !in_guard && !looks.looks(&arm.body, name)
    })
}

/// The arm of a match on a `Result` that takes the `Err` side as
/// "everything else": a `_` or `_name` arm beside an `Ok(…)` arm,
/// with no `Err(…)` arm, that logs nothing.
fn rest_that_is_the_error<'m>(looks: &Looks<'_>, arms: &'m [Arm]) -> Option<&'m Arm> {
    let code = &looks.file.squeezed;
    let starts = |arm: &Arm, with: &str| {
        let (pattern, _) = arms::guard_off(code.slice(arm.pattern.clone()));
        let alternatives = arms::alternatives(pattern);
        alternatives.iter().any(|one| one.starts_with(with))
    };
    if !arms.iter().any(|arm| starts(arm, "Ok(")) || arms.iter().any(|arm| starts(arm, "Err(")) {
        return None;
    }
    arms.iter().find(|arm| {
        let (pattern, _) = arms::guard_off(code.slice(arm.pattern.clone()));
        is_dropped(pattern) && !looks.logs(code.slice(arm.body.clone()))
    })
}

/// (b) The arms of the file's shipped matches that take any error
/// and do not look at it.
fn dropped_in_arms(file: &SourceFile) -> Vec<Found> {
    let looks = Looks::of(file);
    arms::matches(&file.squeezed)
        .iter()
        .filter(|found| !file.in_tests(found.at))
        .flat_map(|found| {
            let taken = found.arms.iter().filter(|arm| arm_drops(&looks, arm));
            let taken = taken.map(|arm| (arm, "an `Err` arm that neither uses the error nor logs"));
            let rest = rest_that_is_the_error(&looks, &found.arms);
            let rest = rest.map(|arm| {
                (
                    arm,
                    "a `_` arm that takes the `Err` of a `Result`, and nothing logged",
                )
            });
            taken.chain(rest).collect::<Vec<_>>()
        })
        .map(|(arm, what)| Found::at(file, arm.pattern.start, what))
        .collect()
}

/// (b) The `if let Err(…) = …` in the file's shipped code that take
/// any error and do not look at it in their block.
fn dropped_in_if_lets(file: &SourceFile) -> Vec<Found> {
    let code = &file.squeezed;
    let text = code.text();
    let looks = Looks::of(file);
    known::uses(file, &["let Err("], false)
        .into_iter()
        .filter(|(at, _)| !known::places(arms::head(text, *at), "if").is_empty())
        .filter(|(at, _)| {
            let open = at + "let Err".len();
            let pattern = code
                .closing(open)
                .map(|close| code.slice(at + "let ".len()..close + 1));
            let Some(name) = pattern.and_then(any_error) else {
                return false;
            };
            let block = arms::find_top(text, open, text.len(), "{");
            let block = block.and_then(|open| Some(open..code.closing(open)? + 1));
            block.is_some_and(|block| !looks.looks(&block, name))
        })
        .map(|(at, _)| {
            Found::at(
                file,
                at,
                "an `if let Err` that neither uses the error nor logs",
            )
        })
        .collect()
}

/// The places where dropping the error is right, each with why.
const RIGHTLY_DROPPED: [Known; 3] = [
    line(
        "crates/flux-app/src/app/settings.rs",
        "Err(_) => name.to_string(),",
        "arm: the theme's failure to load was said once, when it was loaded; the settings page is rebuilt on every change and would say it again each time",
    ),
    line(
        "crates/flux-app/src/app/sidebar/card.rs",
        "Err(_) => folder.display().to_string(),",
        "arm: `strip_prefix` fails when the folder is not under the home folder, which is the question being asked, not a failure",
    ),
    line(
        "crates/flux-app/src/app/input.rs",
        "_ => typed,",
        "arm: only a letter has a control byte; a character that is not one byte is simply typed as it is, which is the question being asked, not a failure",
    ),
];

fn check(found: &[fn(&SourceFile) -> Vec<Found>], how: &str) {
    let found: Vec<Found> = known::flux_files()
        .flat_map(|file| found.iter().flat_map(move |found| found(file)))
        .collect();
    let known: Vec<Known> = RIGHTLY_DROPPED
        .iter()
        .copied()
        .filter(|known| known.why.starts_with(how))
        .collect();
    let faults = known::faults(&found, &known);
    assert!(
        faults.is_empty(),
        "an error is dropped (log what was expected and what came, or return it):\n{}",
        faults.join("\n")
    );
}

/// (a) No closure handed an error drops it.
#[test]
fn no_closure_drops_the_error_it_is_handed() {
    check(&[dropped_in_closures], "closure: ");
}

/// (b) No arm and no `if let` takes any error and neither uses it
/// nor logs.
#[test]
fn no_err_arm_drops_its_error() {
    check(&[dropped_in_arms, dropped_in_if_lets], "arm: ");
}

/// (c) No failed send goes unseen.
#[test]
fn no_send_is_thrown_away() {
    check(&[sends::dropped_sends], "send: ");
}
