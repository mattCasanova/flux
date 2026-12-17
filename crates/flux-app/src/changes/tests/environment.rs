//! What the environment Flux was started with, and the user's own
//! config, can make git do on a call that only reads. Every name that
//! starts with `GIT_` is taken off but four, whatever it is: each trap
//! here is first shown live, by a script between Flux and git that
//! sets the name (or takes out the guard against it), and then Flux's
//! own git, started with the name, must leave no trace of it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::hostile::{markers_taken, partial_clone, payload};
use super::limits::ENV;
use super::repo::{ROOM, Repo};
use crate::changes::ask::Git;
use crate::changes::calls::Side;
use crate::changes::summary::Changes;

/// A repository with one changed file, for the calls to read.
fn one_change(name: &str) -> Repo {
    let repo = Repo::new(name);
    repo.write("f.txt", "aaaa\n");
    repo.commit_all("one");
    repo.write("f.txt", "bbbb\n");
    repo
}

/// The changes, then the changed file's diff: what the page asks.
fn ask_all(repo: &Repo, git: &Git) -> Changes {
    let root = git.root(repo.root()).unwrap();
    let changes = git.changes(&root).unwrap();
    git.diff(&root, &changes.files[0].entry, Side::Tree)
        .unwrap();
    changes
}

/// Which of `files` are there.
fn there(files: &[PathBuf]) -> Vec<&Path> {
    files
        .iter()
        .filter(|file| file.exists())
        .map(PathBuf::as_path)
        .collect()
}

/// The names starting with `GIT_` that reach git as Flux was started
/// with them, written out.
const KEPT: [&str; 4] = [
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_SYSTEM",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_CEILING_DIRECTORIES",
];

/// Names Flux takes off: those that point git at another repository
/// or index, add settings or a file of them, name a program, allow a
/// protocol or write a trace, and one git does not know today.
const TAKEN_OFF: [&str; 19] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_EXTERNAL_DIFF",
    "GIT_DIFF_OPTS",
    "GIT_ATTR_SOURCE",
    "GIT_ALLOW_PROTOCOL",
    "GIT_TRACE",
    "GIT_TRACE_PERFORMANCE",
    "GIT_TRACE_SETUP",
    "GIT_TRACE_PACKET",
    "GIT_SOMETHING_NEW",
];

/// Of the names starting with `GIT_` that Flux was started with, git
/// is handed only those kept, as they were; the rest it gets are the
/// ones Flux sets.
#[test]
fn no_git_name_but_those_kept_reaches_git() {
    let repo = Repo::new("env-names");
    let started_with = TAKEN_OFF.iter().chain(&KEPT);
    let git = started_with.fold(repo.recording_git(), |git, name| {
        git.env(*name, format!("/flux-test/{name}"))
    });
    drop(git.root(repo.root()));
    drop(git.status(&repo.git_root()));
    let calls = repo.recorded();
    assert_eq!(calls.len(), 3);
    let set: BTreeSet<&str> = ENV
        .into_iter()
        .filter(|line| line.starts_with("GIT_"))
        .collect();
    let kept: BTreeSet<String> = KEPT
        .iter()
        .map(|name| format!("{name}=/flux-test/{name}"))
        .collect();
    for (_, env) in &calls {
        assert!(env.iter().any(|line| line.starts_with("HOME=")));
        let reached: BTreeSet<&str> = env
            .iter()
            .map(String::as_str)
            .filter(|line| line.starts_with("GIT_"))
            .collect();
        let expected: BTreeSet<&str> = set
            .iter()
            .copied()
            .chain(kept.iter().map(String::as_str))
            .collect();
        assert_eq!(reached, expected);
    }
}

/// The test of the next, run in a child of this test program: set,
/// the child holds what it was started with.
const CHILD: &str = "FLUX_TEST_STARTED_WITH";
const NEW_NAME: &str =
    "a_git_name_git_does_not_know_today_flux_was_started_with_does_not_reach_git";

/// The environment Flux itself was started with is what it reads, and
/// a name git may add tomorrow is taken off with the rest. A test
/// cannot set its own environment while others run, so it starts this
/// test program again, as a child with the name set, to run this test
/// alone.
#[test]
fn a_git_name_git_does_not_know_today_flux_was_started_with_does_not_reach_git() {
    if std::env::var_os(CHILD).is_some() {
        started_with_a_new_name();
        return;
    }
    let (_, module) = module_path!().split_once("::").unwrap();
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("{module}::{NEW_NAME}"),
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .env("GIT_SOMETHING_NEW", "inherited")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&child.stderr)
    );
}

/// In the child: a program started as any other is (the trap) gets
/// the name; Flux's git does not.
fn started_with_a_new_name() {
    let plain = Command::new("sh")
        .args(["-c", "printf %s \"$GIT_SOMETHING_NEW\""])
        .output()
        .unwrap();
    assert_eq!(plain.stdout, b"inherited", "the trap is live");
    let repo = Repo::new("env-started-with");
    drop(repo.recording_git().root(repo.root()));
    let calls = repo.recorded();
    assert_eq!(calls.len(), 1);
    let reached: Vec<&String> = calls[0]
        .1
        .iter()
        .filter(|line| line.starts_with("GIT_SOMETHING_NEW="))
        .collect();
    assert_eq!(reached, Vec::<&String>::new());
}

/// A `GIT_DIR` handed down to Flux (as a git hook hands one to what
/// it runs) does not send its git to that repository.
#[test]
fn a_git_dir_flux_was_started_with_does_not_send_git_elsewhere() {
    let repo = Repo::new("ask-git-dir");
    let other = repo.other_repository("other", &[("elsewhere.txt", "there\n")]);
    repo.write("here.txt", "here\n");
    let elsewhere = other.join(".git");
    let shown = |git: &Git| -> Vec<String> {
        let status = git.status(&repo.git_root()).unwrap();
        status
            .entries
            .iter()
            .map(|entry| entry.path.shown())
            .collect()
    };
    let flux = repo.flux_git().env("GIT_DIR", &elsewhere);
    assert_eq!(shown(&flux), ["here.txt"]);
    // The trap is real: git that is handed it reads that repository.
    let handed = format!("GIT_DIR='{}' exec git \"$@\"", elsewhere.display());
    let leaky = repo.fake_git(&handed, ROOM);
    assert_eq!(shown(&leaky), ["elsewhere.txt", "here.txt"]);
}

/// `GIT_CONFIG` names the one file `git config` reads, and nothing
/// else reads it: Flux would look for the repository's filter drivers
/// in that file, find none, turn none off, and the repository's clean
/// filter would run on status.
#[test]
fn a_config_file_flux_was_started_with_hides_no_repository_filter() {
    let repo = Repo::new("env-git-config");
    repo.write(".gitattributes", "f.txt filter=drv\n");
    repo.write("f.txt", "aaaa\n");
    repo.commit_all("one");
    // The same size: git must read it, through the filter.
    repo.write("f.txt", "bbbb\n");
    repo.git(&["config", "filter.drv.clean", &payload(&repo, "clean")]);
    let empty = repo.dir().join("empty-config");
    std::fs::write(&empty, "").unwrap();

    let set = format!("GIT_CONFIG='{}' exec git \"$@\"", empty.display());
    ask_all(&repo, &repo.fake_git(&set, ROOM));
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::from(["clean".to_owned()]),
        "the trap is live"
    );

    let changes = ask_all(&repo, &repo.flux_git().env("GIT_CONFIG", &empty));
    assert_eq!(markers_taken(&repo), BTreeSet::new(), "no filter ran");
    assert_eq!(changes.filters_off, ["drv"]);
}

/// `GIT_ALLOW_PROTOCOL` outranks `protocol.allow=never`. With the
/// other guard, `GIT_NO_LAZY_FETCH`, taken out by a script, it alone
/// would let a partial clone fetch, and run the remote's program.
#[test]
fn a_protocol_flux_was_started_with_allowing_lets_a_partial_clone_fetch_nothing() {
    let repo = Repo::new("env-allow-protocol");
    let clone = partial_clone(&repo);
    let ask = |git: &Git| {
        let root = git.root(&clone).unwrap();
        drop(git.changes(&root));
    };

    let set = "unset GIT_NO_LAZY_FETCH; GIT_ALLOW_PROTOCOL=file exec git \"$@\"";
    ask(&repo.fake_git(set, ROOM));
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::from(["uploadpack".to_owned()]),
        "the trap is live"
    );

    let one_guard = "unset GIT_NO_LAZY_FETCH; exec git \"$@\"";
    ask(&repo
        .fake_git(one_guard, ROOM)
        .env("GIT_ALLOW_PROTOCOL", "file"));
    assert_eq!(markers_taken(&repo), BTreeSet::new(), "nothing fetched");
}

/// `GIT_TRACE_PERFORMANCE` and `GIT_TRACE_SETUP`, set to a path, have
/// git add a trace of the call to that file.
#[test]
fn a_trace_file_flux_was_started_with_is_not_written() {
    let repo = one_change("env-trace");
    let names = ["GIT_TRACE_PERFORMANCE", "GIT_TRACE_SETUP"];
    let targets = names.map(|name| repo.dir().join(name));

    let set: Vec<String> = names
        .iter()
        .zip(&targets)
        .map(|(name, target)| format!("export {name}='{}';", target.display()))
        .collect();
    let set = format!("{} exec git \"$@\"", set.join(" "));
    ask_all(&repo, &repo.fake_git(&set, ROOM));
    assert_eq!(there(&targets).len(), 2, "the trap is live");
    for target in &targets {
        std::fs::remove_file(target).unwrap();
    }

    let flux = names
        .iter()
        .zip(&targets)
        .fold(repo.flux_git(), |git, (name, target)| {
            git.env(*name, target)
        });
    ask_all(&repo, &flux);
    assert_eq!(there(&targets), Vec::<&Path>::new(), "no trace written");
}

/// A user's global config may name a trace2 file for every git to
/// write to; `-c` cannot turn that off, but `GIT_TRACE2*=0` does.
#[test]
fn a_trace_file_the_user_s_config_names_is_not_written() {
    let repo = one_change("env-trace2-config");
    let targets: Vec<PathBuf> = ["event", "perf", "normal"]
        .iter()
        .map(|kind| repo.dir().join(format!("trace-{kind}")))
        .collect();
    let config = repo.dir().join("global-config");
    let [event, perf, normal] = [0, 1, 2].map(|at| targets[at].display().to_string());
    let text = format!(
        "[trace2]\n\teventTarget = {event}\n\tperfTarget = {perf}\n\tnormalTarget = {normal}\n"
    );
    std::fs::write(&config, text).unwrap();

    let unset = "unset GIT_TRACE2 GIT_TRACE2_EVENT GIT_TRACE2_PERF; exec git \"$@\"";
    let leaky = repo.fake_git(unset, ROOM).env("GIT_CONFIG_GLOBAL", &config);
    ask_all(&repo, &leaky);
    assert_eq!(there(&targets).len(), 3, "the trap is live");
    for target in &targets {
        std::fs::remove_file(target).unwrap();
    }

    let flux = repo.flux_git().env("GIT_CONFIG_GLOBAL", &config);
    ask_all(&repo, &flux);
    assert_eq!(there(&targets), Vec::<&Path>::new(), "no trace written");
}
