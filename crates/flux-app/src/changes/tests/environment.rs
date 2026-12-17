//! What the environment Flux was started with, and the user's own
//! config, can make git do on a call that only reads. Each trap is
//! first shown live for a call Flux makes, with the one guard against
//! it taken out by a script between Flux and git; then Flux's own git
//! must leave no trace of it.

use std::path::{Path, PathBuf};

use super::repo::{ROOM, Repo};
use crate::changes::ask::Git;
use crate::changes::calls::Side;

/// A repository with one changed file, for the calls to read.
fn one_change(name: &str) -> Repo {
    let repo = Repo::new(name);
    repo.write("f.txt", "aaaa\n");
    repo.commit_all("one");
    repo.write("f.txt", "bbbb\n");
    repo
}

/// The changes, then the changed file's diff: what the page asks.
fn ask_all(repo: &Repo, git: &Git) {
    let root = git.root(repo.root()).unwrap();
    let changes = git.changes(&root).unwrap();
    git.diff(&root, &changes.files[0].entry, Side::Tree)
        .unwrap();
}

/// Which of `files` are there.
fn there(files: &[PathBuf]) -> Vec<&Path> {
    files
        .iter()
        .filter(|file| file.exists())
        .map(PathBuf::as_path)
        .collect()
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
