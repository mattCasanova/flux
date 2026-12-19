//! Global state, each piece by name.
//!
//! A `static` that can change after the program starts is state
//! every function can reach and no signature shows: a test cannot
//! hand in its own, and two tests share one. So each is named here
//! with its reason, and their number is in `limits.rs`, where it
//! only goes down. See `docs/architecture-rules.md`, "Global state".
//!
//! Which statics are state is told from how the item is spelled,
//! not from what its type is: `static mut`, a `static` inside
//! `thread_local!`, or a type that names one of [`CHANGES`] or a
//! word that starts `Atomic`, anywhere in it. A `static` of any other type is a
//! constant with an address (`static BLANK: CellData`), and is let
//! be, in a function or out of one.

use std::ops::Range;

use crate::arms::find_top;
use crate::known;
use crate::limits;
use crate::scan::is_word;
use crate::source::SourceFile;

/// The types that can be changed through a shared reference, or
/// filled in once the program runs. A static whose type names one
/// is state.
const CHANGES: [&str; 12] = [
    "OnceLock",
    "LazyLock",
    "OnceCell",
    "LazyCell",
    "Once",
    "Mutex",
    "RwLock",
    "Condvar",
    "RefCell",
    "Cell",
    "UnsafeCell",
    "SyncUnsafeCell",
];

/// One piece of global state that is let be: its file, its name,
/// and why it is not a value handed to what needs it.
struct Global {
    file: &'static str,
    name: &'static str,
    why: &'static str,
}

const UI_TEXT: &str = "crates/flux-renderer/src/atlas/ui_text.rs";

/// Every piece of global state in shipped code. A new one is added
/// here and `GLOBAL_STATE` in `limits.rs` raised, and the tripwire
/// then wants both said in `loosened.md`.
const KNOWN: [Global; 4] = [
    Global {
        file: UI_TEXT,
        name: "NO_FONT_SAID",
        why: "a missing UI font is logged once, not at every glyph of every frame",
    },
    Global {
        file: UI_TEXT,
        name: "NO_ICON_SAID",
        why: "a missing icon font is logged once, not at every icon of every frame",
    },
    Global {
        file: "crates/flux-app/src/logging.rs",
        name: "CRASH_DIR",
        why: "the panic hook is a plain function and is handed nothing: where to write the crash report is set once at start",
    },
    Global {
        file: "crates/flux-app/src/app/sidebar/facts.rs",
        name: "UNREADABLE",
        why: "a git file that cannot be read is logged once, not at every draw of the sidebar",
    },
];

/// A static that is state: where it is, its name, and what about
/// its spelling says so.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    at: usize,
    name: String,
    how: String,
}

/// The bodies of the file's `thread_local!` blocks.
fn thread_locals(file: &SourceFile) -> Vec<Range<usize>> {
    let code = &file.squeezed;
    code.finds("thread_local!")
        .into_iter()
        .filter_map(|at| {
            let open = at + "thread_local!".len();
            Some(open..code.closing(open)?)
        })
        .collect()
}

/// What in a static's type says it can change, if anything does.
fn changes(ty: &str) -> Option<&str> {
    ty.split(|c: char| !is_word(c))
        .find(|word| CHANGES.contains(word) || word.starts_with("Atomic"))
}

/// The statics in the file's shipped code that are state.
fn state(file: &SourceFile) -> Vec<Found> {
    let text = file.squeezed.text();
    let locals = thread_locals(file);
    known::places(text, "static")
        .into_iter()
        .filter(|at| !file.in_tests(*at))
        // `&'static str` is a lifetime.
        .filter(|at| !text.get(..*at).is_some_and(|before| before.ends_with('\'')))
        .filter_map(|at| {
            let item = text.get(at + "static".len()..)?.trim_start();
            let (mutable, item) = match item.strip_prefix("mut ") {
                Some(item) => (true, item),
                None => (false, item),
            };
            let (name, rest) = item.split_once(':')?;
            let name = name.strip_prefix("r#").unwrap_or(name);
            if name.is_empty() || !name.chars().all(is_word) {
                return None;
            }
            // The type ends at the `=` of the value, or at the `;`
            // of a static with none; one inside brackets
            // (`[u8; 2]`) is part of the type.
            let ends = ["=", ";"]
                .iter()
                .filter_map(|end| find_top(rest, 0, rest.len(), end));
            let ty = rest.get(..ends.min().unwrap_or(rest.len()))?;
            let how = if mutable {
                "`static mut`".to_string()
            } else if locals.iter().any(|local| local.contains(&at)) {
                "in `thread_local!`".to_string()
            } else {
                format!("its type names `{}`", changes(ty)?)
            };
            Some(Found {
                at,
                name: name.to_string(),
                how,
            })
        })
        .collect()
}

/// The files that ship: Flux's own, but for `flux-testlog`, which
/// only tests link (`edges.rs` lets no crate ship it).
fn shipped_files() -> impl Iterator<Item = &'static SourceFile> {
    known::flux_files().filter(|file| !file.name.starts_with("crates/flux-testlog/"))
}

/// What is wrong between the state found, as `(file, name, place,
/// how)`, and the list.
fn faults(found: &[(&str, &str, String, &str)], known: &[Global]) -> Vec<String> {
    let listed = |file: &str, name: &str| known.iter().any(|k| k.file == file && k.name == name);
    let new = found
        .iter()
        .filter(|(file, name, _, _)| !listed(file, name))
        .map(|(_, name, place, how)| {
            format!(
                "{place}: `static {name}` is global state ({how}) and globals.rs does not name it.\n    \
                 Hand the value to what needs it. If it must be a static, add it to `KNOWN` \
                 with its reason and raise GLOBAL_STATE in limits.rs."
            )
        });
    let gone = known
        .iter()
        .filter(|k| {
            !found
                .iter()
                .any(|(file, name, _, _)| *file == k.file && *name == k.name)
        })
        .map(|k| {
            format!(
                "{} `static {}`: named in globals.rs, and no such state is there; \
                 take it off `KNOWN` and lower GLOBAL_STATE in limits.rs",
                k.file, k.name
            )
        });
    let bare = known
        .iter()
        .filter(|k| k.why.split_whitespace().count() < 3)
        .map(|k| format!("{} `static {}`: let be with no reason", k.file, k.name));
    new.chain(gone).chain(bare).collect()
}

/// Shipped code holds the pieces of global state `KNOWN` names and
/// no other, and there are `GLOBAL_STATE` of them: no more, and no
/// fewer until the number is lowered.
#[test]
fn global_state_is_named_and_only_goes_down() {
    let found: Vec<(&SourceFile, Found)> = shipped_files()
        .flat_map(|file| state(file).into_iter().map(move |found| (file, found)))
        .collect();
    let said: Vec<(&str, &str, String, &str)> = found
        .iter()
        .map(|(file, found)| {
            (
                file.name.as_str(),
                found.name.as_str(),
                file.place(found.at),
                found.how.as_str(),
            )
        })
        .collect();
    let faults = faults(&said, &KNOWN);
    assert!(faults.is_empty(), "global state:\n{}", faults.join("\n"));
    let (now, limit) = (found.len(), limits::GLOBAL_STATE);
    assert!(
        now <= limit,
        "global state: {now} statics in shipped code, and GLOBAL_STATE in limits.rs allows {limit}.\n\
         This count only goes down."
    );
    assert!(
        now >= limit,
        "global state: {now} statics in shipped code, fewer than the {limit} that GLOBAL_STATE \
         in limits.rs allows.\nLower GLOBAL_STATE to {now} in this change, so the gain is kept."
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<(String, String)> {
        state(&SourceFile::of("crates/flux-x/src/a.rs", text))
            .into_iter()
            .map(|found| (found.name, found.how))
            .collect()
    }

    fn one(name: &str, how: &str) -> Vec<(String, String)> {
        vec![(name.to_string(), how.to_string())]
    }

    #[test]
    fn a_static_that_can_change_is_state() {
        assert_eq!(
            names("static SAID: AtomicBool = AtomicBool::new(false);\n"),
            one("SAID", "its type names `AtomicBool`")
        );
        assert_eq!(
            names("pub(crate) static DIR: std::sync::OnceLock<PathBuf> = OnceLock::new();\n"),
            one("DIR", "its type names `OnceLock`")
        );
        assert_eq!(
            names("static r#SAID: AtomicBool = AtomicBool::new(false);\n"),
            one("SAID", "its type names `AtomicBool`")
        );
        assert_eq!(
            names("static mut r#COUNT: [u8; 2] = [0; 2];\n"),
            one("COUNT", "`static mut`")
        );
        assert_eq!(
            names("static mut COUNT: u32 = 0;\n"),
            one("COUNT", "`static mut`")
        );
        assert_eq!(
            names(
                "thread_local! {\n    /// Why.\n    static SEEN: Vec<u8> = const { Vec::new() };\n}\n"
            ),
            one("SEEN", "in `thread_local!`")
        );
        assert_eq!(
            names("thread_local!(static SEEN: RefCell<u8> = RefCell::new(0));\n"),
            one("SEEN", "in `thread_local!`")
        );
        assert_eq!(
            names("fn a() {\n    static ONCE: Once = Once::new();\n}\n"),
            one("ONCE", "its type names `Once`")
        );
        for ty in [
            "([u8; 2], AtomicBool)",
            "([u8; 2], Mutex<Vec<u8>>)",
            "Mutex<Vec<u8>>",
            "std::sync::RwLock<u8>",
            "LazyLock<Table>",
            "Cell<u8>",
            "[AtomicU8; 4]",
            "Option<&'static Mutex<u8>>",
        ] {
            assert_eq!(
                names(&format!("static A: {ty} = make();\n")).len(),
                1,
                "{ty}"
            );
        }
    }

    #[test]
    fn a_static_that_cannot_change_is_a_constant() {
        let none = |text: &str| assert_eq!(names(text), [], "{text}");
        none(
            "fn get() -> &'static CellData {\n    static BLANK: CellData = CellData { character: ' ' };\n    &BLANK\n}\n",
        );
        none("static NAMES: [&'static str; 2] = [\"a\", \"b\"];\n");
        none("fn a(text: &'static str) -> &'static str { text }\n");
        none("// static A: Mutex<u8> = Mutex::new(0);\nfn a() { say(\"static B: Once\"); }\n");
        none("static PAIR: ([u8; 2], u8) = ([0; 2], 0);\n");
        none("unsafe extern \"C\" {\n    static environ: *const u8;\n}\nfn a(m: Mutex<u8>) {}\n");
        // The value is not read, only the type.
        none("static PAIR: Pair = Pair(Mutex::new(0));\n");
        none(
            "#[cfg(test)]\nmod tests {\n    static SAID: AtomicBool = AtomicBool::new(false);\n}\n",
        );
        let tests = SourceFile::of(
            "crates/flux-x/tests/a.rs",
            "static SAID: AtomicBool = AtomicBool::new(false);\n",
        );
        assert_eq!(state(&tests), []);
    }

    #[test]
    fn state_must_be_on_the_list_and_the_list_must_be_true() {
        let known = [Global {
            file: "crates/flux-x/src/a.rs",
            name: "SAID",
            why: "it is said once",
        }];
        let said = ("crates/flux-x/src/a.rs", "SAID", "a.rs:1".to_string(), "x");
        let other = ("crates/flux-x/src/b.rs", "SAID", "b.rs:3".to_string(), "x");
        let found = [said, other];
        assert_eq!(faults(&found[..1], &known), [""; 0]);
        let new = faults(&found, &known);
        assert_eq!(new.len(), 1);
        assert!(new[0].starts_with("b.rs:3: `static SAID` is global state (x)"));
        let gone = faults(&[], &known);
        assert_eq!(gone.len(), 1);
        assert!(gone[0].contains("no such state is there"));
        let bare = [Global {
            why: "because",
            ..known[0]
        }];
        assert_eq!(
            faults(&found[..1], &bare),
            ["crates/flux-x/src/a.rs `static SAID`: let be with no reason"]
        );
    }
}
