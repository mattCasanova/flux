//! Nothing is loosened quietly.
//!
//! Every limit here and in `clippy.toml` is easy to raise, every
//! lint easy to turn off, and the gate script easy to shorten, in
//! the same change that needs it. [`nothing_is_loosened`] compares
//! this tree with the commit it started from and fails on each such
//! change that `loosened.md` does not name, in a line added by the
//! same change. So a loosening is always one line, with its reason,
//! in one file a reviewer reads.
//!
//! What it compares: `clippy.toml` and the lint tables (`compare`),
//! every `#[expect]` (`expects`), the gate's own files, this crate's
//! code among them (`gate`), and the record itself (`record`).
//!
//! This is a tripwire, not a lock. The change that loosens a rule
//! could as well delete this test, or the line of the gate that runs
//! it, and say so in one line among others; nothing in the
//! repository can stop that. What it does is make a loosening loud:
//! it cannot happen by accident, in passing, or without a line that
//! says what was done.

use std::io::Write;
use std::process::{Command, Stdio};

use crate::source::{self, Texts, Tree};

mod compare;
mod expects;
mod gate;
mod record;
mod tests;

/// Where loosenings are named, from the top of the repository.
const DECLARED: &str = "crates/flux-rules/loosened.md";
const CLIPPY: &str = "clippy.toml";
const MANIFEST: &str = "Cargo.toml";
const LIMITS: &str = "crates/flux-rules/src/limits.rs";

/// Said when no base can be found.
const HOW: &str = "The tripwire needs a commit to compare with and does not pass without one.\n\
    Name it: FLUX_BASE=<sha> scripts/gate.sh (the commit this change started from).\n\
    Unset, it is the merge base of HEAD and origin/master, which needs git and that branch.";

/// Run git at the top of the repository and take what it prints.
fn git(args: &[&str], input: Option<String>) -> Result<Vec<u8>, String> {
    let said = |what: &str| format!("`git {}` {what}", args.join(" "));
    let mut child = Command::new("git")
        .args(args)
        .current_dir(source::root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| said(&format!("could not be run: {e}")))?;
    // Written from a thread: git may fill its output before it has
    // read all of its input.
    let stdin = child.stdin.take();
    let writer = std::thread::spawn(move || match (stdin, input) {
        (Some(mut stdin), Some(input)) => stdin.write_all(input.as_bytes()),
        _ => Ok(()),
    });
    let output = child
        .wait_with_output()
        .map_err(|e| said(&format!("did not finish: {e}")))?;
    match writer.join() {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Err(said(&format!("did not take its input: {e}"))),
        Err(_) => return Err(said("was not given its input")),
    }
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(said(&format!("failed: {}", stderr.trim())));
    }
    Ok(output.stdout)
}

fn git_line(args: &[&str]) -> Result<String, String> {
    Ok(String::from_utf8_lossy(&git(args, None)?)
        .trim()
        .to_string())
}

/// The commit a name stands for, refused if the name is empty or
/// all zeros (what a first push gives as the commit before it).
fn usable(named: &str) -> Result<&str, String> {
    let named = named.trim();
    if named.is_empty() {
        Err("the base commit is named by an empty string".to_string())
    } else if named.bytes().all(|byte| byte == b'0') {
        Err(format!(
            "the base commit is all zeros ({named}): there is no commit before this one"
        ))
    } else {
        Ok(named)
    }
}

/// The commit this change started from: `FLUX_BASE` if set, else
/// where HEAD left `origin/master`. When HEAD is on `origin/master`
/// itself, that is HEAD for work not yet committed, and HEAD's
/// first parent for a clean tree (the change is the last commit).
fn base() -> Result<String, String> {
    let named = match std::env::var("FLUX_BASE") {
        Ok(named) => named,
        Err(std::env::VarError::NotPresent) => local_base()?,
        Err(e) => return Err(format!("FLUX_BASE cannot be read: {e}")),
    };
    let named = usable(&named)?;
    git_line(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("{named}^{{commit}}"),
    ])
    .map_err(|e| format!("{named} is not a commit in this repository ({e})"))
}

fn local_base() -> Result<String, String> {
    let head = git_line(&["rev-parse", "HEAD"])?;
    let fork = git_line(&["merge-base", "HEAD", "origin/master"])?;
    if fork != head {
        Ok(fork)
    } else if git_line(&["--no-optional-locks", "status", "--porcelain"])?.is_empty() {
        git_line(&["rev-parse", "HEAD^1"])
    } else {
        Ok(head)
    }
}

/// What `git cat-file --batch` printed for `names`, as their texts.
fn blobs(names: &[&str], mut printed: &[u8]) -> Result<Texts, String> {
    let mut texts = Texts::new();
    for name in names {
        let cut = |why: &str| format!("git's answer for {name} {why}");
        let end = printed.iter().position(|byte| *byte == b'\n');
        let (header, rest) = printed.split_at(end.ok_or_else(|| cut("has no first line"))?);
        let header = String::from_utf8_lossy(header);
        let size = header
            .rsplit(' ')
            .next()
            .and_then(|size| size.parse::<usize>().ok());
        let size = size.ok_or_else(|| cut(&format!("is `{header}`")))?;
        let body = rest.get(1..=size).ok_or_else(|| cut("is cut short"))?;
        texts.insert(
            (*name).to_string(),
            String::from_utf8_lossy(body).into_owned(),
        );
        printed = rest.get(size + 2..).unwrap_or(&[]);
    }
    Ok(texts)
}

/// Every file the rules read, as it was at the commit `base`.
fn texts_at(base: &str) -> Result<Texts, String> {
    let listed = git_line(&["ls-tree", "-r", "--name-only", base])?;
    let names: Vec<&str> = listed
        .lines()
        .filter(|name| source::is_read(name))
        .collect();
    let asked: Vec<String> = names
        .iter()
        .map(|name| format!("{base}:{name}\n"))
        .collect();
    blobs(
        &names,
        &git(&["cat-file", "--batch"], Some(asked.concat()))?,
    )
}

/// Every loosening between two states of the repository, each as
/// the words `loosened.md` must name it by.
fn loosenings(before: &Texts, after: &Texts) -> Vec<String> {
    let text = |texts: &'_ Texts, name: &str| texts.get(name).cloned().unwrap_or_default();
    let mut found = compare::clippy(&text(before, CLIPPY), &text(after, CLIPPY));
    found.extend(compare::lints(
        &text(before, MANIFEST),
        &text(after, MANIFEST),
    ));
    found.extend(expects::added(&Tree::of(before), &Tree::of(after)));
    found.extend(compare::limits(&text(before, LIMITS), &text(after, LIMITS)));
    found.extend(gate::gate(before, after));
    found
}

/// What is wrong between two states: a record that was edited, each
/// loosening no new line of the record names, and each new line
/// that names a loosening this change does not make. (A line that
/// was in the record at the base is not asked to match anything:
/// what it named may since have been undone.)
fn faults(before: &Texts, after: &Texts) -> Vec<String> {
    let text = |texts: &'_ Texts| texts.get(DECLARED).cloned().unwrap_or_default();
    let record = record::read(&text(before), &text(after));
    let made = loosenings(before, after);
    let quiet = made
        .iter()
        .filter(|loosening| !record.named.contains(*loosening))
        .map(|loosening| format!("not named in {DECLARED}:\n    - {loosening}: <why>"));
    let idle = record
        .named
        .iter()
        .filter(|named| !made.contains(named))
        .map(|named| format!("named in {DECLARED} but not made by this change:\n    - {named}"));
    let broken = record
        .faults
        .iter()
        .map(|fault| format!("{DECLARED}: {fault}"));
    broken.chain(quiet).chain(idle).collect()
}

/// The rules' own numbers are plain: `limits.rs` holds nothing but
/// `pub(crate) const NAME: usize = N;` lines, each name once. A
/// second definition under a `cfg`, or a number worked out some
/// other way, would let a limit be raised where the comparison does
/// not look.
#[test]
fn the_limits_are_plain_numbers_each_set_once() {
    let text = std::fs::read_to_string(source::root().join(LIMITS)).expect("limits.rs is readable");
    let (values, faults) = compare::limit_values(&text);
    assert!(faults.is_empty(), "{LIMITS}:\n{}", faults.join("\n"));
    assert!(
        values.len() >= 2,
        "{LIMITS} sets only {} limits",
        values.len()
    );
}

/// See the top of this file. It fails closed: with no git, no base
/// commit, or a base of all zeros it fails and says how to name one.
/// It never passes for want of something to compare with.
#[test]
fn nothing_is_loosened() {
    let base = base().unwrap_or_else(|why| panic!("{why}\n{HOW}"));
    let before = texts_at(&base).unwrap_or_else(|why| panic!("{why}\n{HOW}"));
    let faults = faults(&before, &source::texts_here());
    assert!(
        faults.is_empty(),
        "compared with {base}, a rule is loosened and the change does not say so.\n\
         Each loosening is one line in {DECLARED}, added by the change that makes it:\n\n{}\n",
        faults.join("\n")
    );
}
