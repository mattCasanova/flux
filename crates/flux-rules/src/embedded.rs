//! Every file the renderer embeds is one the scene pictures are
//! compared by.
//!
//! `scripts/scenes.sh` draws nothing when nothing a picture is made
//! from has changed, and `scripts/scenes.sh --inputs` prints what it
//! takes that to be: the crates the renderer is built from, and the
//! files outside them that their code embeds (`include_str!`,
//! `include_bytes!`, `include_wgsl!`), which the script finds by
//! reading the code with a pattern. This rule finds the embedded
//! files again, its own way, and fails if one is missing from the
//! script's list or is named in a way neither can follow. So a
//! shader or a font that the script does not know cannot change
//! with no picture drawn. See `docs/architecture-rules.md`, "What
//! is drawn does not change unseen".

use std::process::Command;

use crate::scan;
use crate::source::{self, Tree};

/// A file embedded by name: the path as it is written, or else the
/// line of an `include_…!` that names its file some other way.
type Embed = Result<String, usize>;

/// Where the word that starts with `include_` and stands at or
/// after `from` ends, if there is one.
fn next_word(code: &[char], from: usize) -> Option<usize> {
    const START: [char; 8] = ['i', 'n', 'c', 'l', 'u', 'd', 'e', '_'];
    let mut at = from;
    while at + START.len() <= code.len() {
        let starts = code.get(at..at + START.len()) == Some(&START[..]);
        let alone = at == 0 || !code.get(at - 1).copied().is_some_and(scan::is_word);
        if starts && alone {
            let rest = code.get(at..).unwrap_or(&[]);
            let length = rest.iter().take_while(|c| scan::is_word(**c)).count();
            return Some(at + length);
        }
        at += 1;
    }
    None
}

/// The first place at or after `at` that is not white space.
fn past_space(code: &[char], at: usize) -> usize {
    let rest = code.get(at..).unwrap_or(&[]);
    at + rest.iter().take_while(|c| c.is_whitespace()).count()
}

/// Every `include_…!` of `text` (comments and strings left out):
/// what it names when that is one plain string, its line when not.
fn embeds(text: &str) -> Vec<Embed> {
    let code: Vec<char> = scan::code(text).chars().collect();
    let raw: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(end) = next_word(&code, from) {
        from = end;
        let bang = past_space(&code, end);
        if code.get(bang) != Some(&'!') {
            continue;
        }
        let open = past_space(&code, bang + 1);
        let quote = past_space(&code, open + 1);
        let opened = matches!(code.get(open), Some('(' | '[' | '{'));
        let close = code
            .get(quote + 1..)
            .and_then(|rest| rest.iter().position(|c| *c == '"'))
            .map(|length| quote + 1 + length);
        let named = match close {
            Some(close) if opened && code.get(quote) == Some(&'"') => raw
                .get(quote + 1..close)
                .map(|path| path.iter().collect::<String>())
                .filter(|path| !path.contains('\\')),
            _ => None,
        };
        let line = raw.iter().take(end).filter(|c| **c == '\n').count() + 1;
        found.push(named.ok_or(line));
    }
    found
}

/// The file `written` names from inside the file `from`, as a path
/// from the top of the repository; `None` if it is outside.
fn resolved(from: &str, written: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in written.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// What `scripts/scenes.sh --inputs` prints: the paths the scene
/// pictures are compared by. Panics, saying why, when the script
/// cannot answer: the rule never passes for want of an answer.
fn inputs() -> Vec<String> {
    let out = Command::new("bash")
        .current_dir(source::root())
        .args(["scripts/scenes.sh", "--inputs"])
        .output()
        .unwrap_or_else(|e| panic!("scripts/scenes.sh --inputs did not run: {e}"));
    assert!(
        out.status.success(),
        "scripts/scenes.sh --inputs failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let printed = String::from_utf8_lossy(&out.stdout);
    printed.lines().map(str::to_string).collect()
}

/// What is wrong with what the file `name` embeds, given the paths
/// the pictures are compared by.
fn faults_of(name: &str, text: &str, inputs: &[String]) -> Vec<String> {
    let under = |path: &str| {
        inputs
            .iter()
            .any(|input| path == input || path.starts_with(&format!("{input}/")))
    };
    embeds(text)
        .into_iter()
        .filter_map(|embed| match embed {
            Err(line) => Some(format!(
                "{name}:{line}: an `include_…!` that does not name its file with one plain string"
            )),
            Ok(written) => match resolved(name, &written) {
                None => Some(format!("{name}: embeds {written}, outside the repository")),
                Some(path) if !source::root().join(&path).is_file() => {
                    Some(format!("{name}: embeds {path}, which is not there"))
                }
                Some(path) if !under(&path) => Some(format!(
                    "{name}: embeds {path}, which scripts/scenes.sh --inputs does not list"
                )),
                Some(_) => None,
            },
        })
        .collect()
}

/// Each file embedded by the crates the scene pictures are drawn
/// from is on the script's own list of what a picture is made from.
#[test]
fn what_the_renderer_embeds_is_compared_before_a_picture_is_skipped() {
    let inputs = inputs();
    let crates: Vec<String> = inputs
        .iter()
        .filter(|input| source::root().join(input).is_dir())
        .map(|input| format!("{input}/"))
        .collect();
    assert!(
        crates.iter().any(|name| name == "crates/flux-renderer/"),
        "scripts/scenes.sh --inputs does not list the renderer:\n{}",
        inputs.join("\n")
    );
    let faults: Vec<String> = Tree::here()
        .files
        .iter()
        .filter(|file| crates.iter().any(|name| file.name.starts_with(name)))
        .flat_map(|file| faults_of(&file.name, &file.lines.join("\n"), &inputs))
        .collect();
    assert!(
        faults.is_empty(),
        "a picture could change with none drawn (scripts/scenes.sh would skip):\n{}",
        faults.join("\n")
    );
}

#[test]
fn an_embedded_file_is_read_from_the_code() {
    let text = "// include_str!(\"no.txt\")\n\
        const A: &str = include_str!(\"../a.txt\");\n\
        const B: &[u8] = include_bytes!(\n    \"b/c.bin\"\n);\n\
        let s = \"include_str!(\\\"no.txt\\\")\";\n\
        let d = wgpu::include_wgsl!(\"d.wgsl\");\n\
        fn include_all() {}\n";
    let found = embeds(text);
    let wanted: Vec<Embed> = ["../a.txt", "b/c.bin", "d.wgsl"]
        .iter()
        .map(|path| Ok((*path).to_string()))
        .collect();
    assert_eq!(found, wanted);
}

#[test]
fn an_embed_not_named_by_a_plain_string_is_a_fault() {
    assert_eq!(embeds("include_str!(concat!(\"a\", \"b\"));\n"), [Err(1)]);
    assert_eq!(embeds("\ninclude_bytes!(PATH);\n"), [Err(2)]);
    assert_eq!(embeds("include_str!(r\"a.txt\");\n"), [Err(1)]);
    assert_eq!(embeds("include_str!(\"a\\\\b.txt\");\n"), [Err(1)]);
}

#[test]
fn an_embedded_path_is_followed_from_its_file() {
    let from = "crates/flux-renderer/src/core/pipeline.rs";
    assert_eq!(
        resolved(from, "../../../../resources/shaders/cell.wgsl").as_deref(),
        Some("resources/shaders/cell.wgsl")
    );
    assert_eq!(
        resolved(from, "./x.txt").as_deref(),
        Some("crates/flux-renderer/src/core/x.txt")
    );
    assert_eq!(resolved(from, "../../../../../x.txt"), None);
}

#[test]
fn a_file_the_script_does_not_list_is_a_fault() {
    let inputs = ["crates/flux-renderer".to_string()];
    let name = "crates/flux-renderer/src/core/pipeline.rs";
    let text = "const S: &str = include_str!(\"../../../../Cargo.toml\");\n";
    let faults = faults_of(name, text, &inputs);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults.concat().contains("does not list"), "{faults:?}");
    let inside = "const S: &str = include_str!(\"pipeline.rs\");\n";
    assert_eq!(faults_of(name, inside, &inputs), Vec::<String>::new());
}
