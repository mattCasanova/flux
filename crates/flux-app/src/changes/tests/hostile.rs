//! Repositories whose own config tries each way known to make `git
//! status` or `git diff` run a program. Each program, a "payload",
//! only writes a marker file named for its way in, in the scratch
//! folder. git is first run as a shell's prompt or a careless tool
//! would run it, and every marker must appear: the trap is real.
//! Then Flux asks all it asks, and no marker may appear.

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::repo::{ROOM, Repo};
use crate::changes::AskError;
use crate::changes::ask::Git;
use crate::changes::calls::{Root, Side};
use crate::changes::summary::Changes;

/// The command that runs the payload for `way`, which names its
/// marker.
pub(super) fn payload(repo: &Repo, way: &str) -> String {
    let script = repo.dir().join("payload");
    if !script.exists() {
        let marker = repo.dir().join("marker-");
        let text = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\"$1\"\nexit 0\n",
            marker.display()
        );
        std::fs::write(&script, text).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    format!("{} {way}", script.display())
}

/// The ways in whose markers are there now, and the markers removed.
pub(super) fn markers_taken(repo: &Repo) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for file in std::fs::read_dir(repo.dir()).unwrap() {
        let file = file.unwrap();
        let name = file.file_name().into_string().unwrap();
        if let Some(way) = name.strip_prefix("marker-") {
            found.insert(way.to_owned());
            std::fs::remove_file(file.path()).unwrap();
        }
    }
    found
}

/// Give `file` another time, its bytes as they were: git must read it
/// again to know whether it changed. An hour back: a time after the
/// index's own would leave git unsure, and it would write nothing.
fn touch(file: &Path) {
    touch_back(file, 1);
}

/// The same, `hours` back: two calls a different number of hours
/// back give the file two different times.
fn touch_back(file: &Path, hours: u64) {
    let earlier = SystemTime::now() - Duration::from_secs(3600 * hours);
    std::fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(earlier)
        .unwrap();
}

/// What the page asks: the changes, then every diff of every file
/// listed, on each side it has. The diffs that failed.
fn ask_everything(repo: &Repo, root: &Root) -> (Changes, Vec<AskError>) {
    let git = repo.flux_git();
    let changes = git.changes(root).unwrap();
    let mut failed = Vec::new();
    for file in &changes.files {
        let stands = file.entry.stands;
        let sides = [
            (Side::Staged, stands.staged().is_some()),
            (
                Side::Tree,
                stands.changed().is_some() || stands.staged().is_none(),
            ),
        ];
        for (side, has_it) in sides {
            if let (true, Err(error)) = (has_it, git.diff(root, &file.entry, side)) {
                failed.push(error);
            }
        }
    }
    (changes, failed)
}

/// Ways in through the repository's `.git/config`, its
/// `.gitattributes` and its hooks.
const WAYS_IN: [&str; 8] = [
    // `core.fsmonitor`: status and diff start it.
    "fsmonitor",
    // A clean filter: run to compare a changed file with the index.
    "clean",
    // A long-running filter process, the same.
    "process",
    // `diff.<driver>.textconv`: run to show a diff.
    "textconv",
    // `diff.<driver>.command`: an external diff for some files.
    "command",
    // `diff.external`: an external diff for all files.
    "external",
    // `.git/hooks/post-index-change`: run when the index is written.
    "hook",
    // A clean filter on a file git does not track yet.
    "untracked",
];

fn set_the_traps(repo: &Repo) {
    let attributes = "clean.txt filter=clean_drv\nprocess.txt filter=process_drv\n\
                      textconv.txt diff=tc\ncommand.txt diff=cmd\nnew.txt filter=untracked_drv\n";
    repo.write(".gitattributes", attributes);
    for name in [
        "clean", "process", "textconv", "command", "plain", "touched",
    ] {
        repo.write(format!("{name}.txt"), "aaaa\n");
    }
    repo.commit_all("before the traps");
    // The same size, so git must read them to know they changed.
    for name in ["clean", "process", "textconv", "command", "plain"] {
        repo.write(format!("{name}.txt"), "bbbb\n");
    }
    repo.git(&["add", "textconv.txt", "command.txt"]);
    repo.write("new.txt", "new\n");
    // Set last: from here, git as the tests' hands sets them off.
    let config = [
        ("core.fsmonitor", "fsmonitor"),
        ("filter.clean_drv.clean", "clean"),
        ("filter.process_drv.process", "process"),
        ("diff.tc.textconv", "textconv"),
        ("diff.cmd.command", "command"),
        ("diff.external", "external"),
        ("filter.untracked_drv.clean", "untracked"),
    ];
    for (key, way) in config {
        repo.git(&["config", key, &payload(repo, way)]);
    }
    set_the_hook(repo);
}

/// A `post-index-change` hook that runs the payload for "hook".
fn set_the_hook(repo: &Repo) {
    let hook = repo.root().join(".git/hooks/post-index-change");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        format!("#!/bin/sh\n{} hook\n", payload(repo, "hook")),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Run git as a person's prompt would, and see every trap go off.
fn set_off_every_trap(repo: &Repo) {
    touch(&repo.root().join("touched.txt"));
    let as_a_prompt_would: [&[&str]; 6] = [
        // First, for after another's refresh nothing would be written;
        // with no external diff, which turns the refresh off; and
        // with the process filter off, which would end git before it
        // writes (the refresh reads every file).
        &[
            "-c",
            "filter.process_drv.process=",
            "diff",
            "--no-ext-diff",
            "--",
            "touched.txt",
        ],
        &["diff", "--", "plain.txt"],
        &["status"],
        &["diff", "--cached"],
        &["diff", "--cached", "--no-ext-diff"],
        &["diff", "--no-index", "/dev/null", "new.txt"],
    ];
    for args in as_a_prompt_would {
        drop(repo.plain_git_in(repo.root(), args));
    }
    assert_eq!(
        markers_taken(repo),
        WAYS_IN.map(str::to_owned).into(),
        "every trap is live"
    );
}

#[test]
fn no_program_a_repository_names_is_run_by_what_flux_asks() {
    let repo = Repo::new("hostile");
    set_the_traps(&repo);
    set_off_every_trap(&repo);
    for name in ["touched", "clean", "process"] {
        touch(&repo.root().join(format!("{name}.txt")));
    }

    let index = std::fs::read(repo.root().join(".git/index")).unwrap();
    let (changes, failed) = ask_everything(&repo, &repo.git_root());
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::new(),
        "Flux ran none of them"
    );
    assert_eq!(failed, []);
    assert_eq!(
        changes.filters_off,
        ["clean_drv", "process_drv", "untracked_drv"]
    );
    let listed: Vec<String> = changes
        .files
        .iter()
        .map(|file| file.entry.path.shown())
        .collect();
    assert_eq!(
        listed,
        [
            "clean.txt",
            "command.txt",
            "plain.txt",
            "process.txt",
            "textconv.txt",
            "new.txt"
        ]
    );
    // Put back as it was, under another time, once listed: what an
    // everyday `git diff` would refresh the index for, and write it.
    repo.write("plain.txt", "aaaa\n");
    touch(&repo.root().join("plain.txt"));
    let plain = &changes.files[2].entry;
    let diff = repo
        .flux_git()
        .diff(&repo.git_root(), plain, Side::Tree)
        .unwrap();
    assert!(diff.parts.is_empty());
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::new(),
        "Flux wrote no index, so ran no hook"
    );
    let after = std::fs::read(repo.root().join(".git/index")).unwrap();
    assert!(index == after, "the index is as it was");
}

/// Flux's own git with guards taken out by a script between them:
/// `GIT_OPTIONAL_LOCKS` always, and `core.hooksPath=/dev/null` too
/// when `hooks_too`. The rest of each call is Flux's.
fn flux_git_without_locks(repo: &Repo, hooks_too: bool) -> Git {
    let hooks = if hooks_too {
        "core.hooksPath=/dev/null) a=flux.test.dropped=hooks ;;"
    } else {
        ""
    };
    let script = format!(
        "for a do\n  shift\n  case \"$a\" in {hooks} *) ;; esac\n  set -- \"$@\" \"$a\"\ndone\nunset GIT_OPTIONAL_LOCKS\nexec git \"$@\""
    );
    repo.fake_git(&script, ROOM)
}

/// Where Flux's own `git status` does write the index (were optional
/// locks allowed), the repository's hook still does not run.
#[test]
fn a_hook_does_not_run_even_where_flux_s_git_writes_the_index() {
    let repo = Repo::new("hostile-hook");
    repo.write("f.txt", "aaaa\n");
    repo.commit_all("one");
    set_the_hook(&repo);
    let index = || std::fs::read(repo.root().join(".git/index")).unwrap();
    let file = repo.root().join("f.txt");

    // Both guards out: Flux's status rewrites the index, and git runs
    // the hook. The trap is live for a call Flux makes.
    touch_back(&file, 1);
    let before = index();
    flux_git_without_locks(&repo, true)
        .status(&repo.git_root())
        .unwrap();
    assert!(before != index(), "git rewrote the index");
    assert_eq!(markers_taken(&repo), BTreeSet::from(["hook".to_owned()]));

    // `core.hooksPath=/dev/null` alone keeps it from running.
    touch_back(&file, 2);
    let before = index();
    flux_git_without_locks(&repo, false)
        .status(&repo.git_root())
        .unwrap();
    assert!(before != index(), "git rewrote the index");
    assert_eq!(markers_taken(&repo), BTreeSet::new(), "no hook ran");
}

/// A partial clone of the repository, missing the blob of its one
/// changed file, whose remote names the payload "uploadpack" as the
/// program a fetch runs. git as a person runs it fetches, and the
/// trap is shown live. The clone's folder.
pub(super) fn partial_clone(repo: &Repo) -> PathBuf {
    repo.write("f.txt", "aaaa\n");
    repo.commit_all("one");
    repo.git(&["config", "uploadpack.allowFilter", "true"]);
    let source = format!("file://{}", repo.root().display());
    let clone = repo.dir().join("clone");
    let cloned = repo.plain_git_in(
        repo.dir(),
        &[
            "clone",
            "-q",
            "--filter=blob:none",
            "--no-checkout",
            &source,
            "clone",
        ],
    );
    assert!(
        cloned.status.success(),
        "{}",
        String::from_utf8_lossy(&cloned.stderr)
    );
    assert!(repo.plain_git_in(&clone, &["reset", "-q"]).status.success());
    std::fs::write(clone.join("f.txt"), "bbbb\n").unwrap();
    let uploadpack = payload(repo, "uploadpack");
    assert!(
        repo.plain_git_in(&clone, &["config", "remote.origin.uploadpack", &uploadpack])
            .status
            .success()
    );
    drop(repo.plain_git_in(&clone, &["diff"]));
    assert_eq!(
        markers_taken(repo),
        BTreeSet::from(["uploadpack".to_owned()]),
        "the trap is live"
    );
    clone
}

#[test]
fn a_partial_clone_fetches_nothing_so_runs_nothing() {
    let repo = Repo::new("hostile-lazy");
    let clone = partial_clone(&repo);
    let git = repo.flux_git();
    let root = git.root(&clone).unwrap();
    let status = git.status(&root).unwrap();
    let fetch_refused = |error: AskError| match error {
        AskError::Failed { code, stderr, .. } => (code, stderr),
        other => panic!("{other:?}"),
    };
    let diff = fetch_refused(git.diff(&root, &status.entries[0], Side::Tree).unwrap_err());
    let counts = fetch_refused(git.changes(&root).unwrap_err());
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::new(),
        "Flux fetched nothing"
    );
    for refused in [diff, counts] {
        assert_eq!(refused.0, Some(128));
        // git 2.44 and later: "could not fetch"; before, the transport
        // is refused by `protocol.allow=never`.
        assert!(refused.1.starts_with("fatal: "), "{refused:?}");
    }
}

/// A repository may allow a protocol for itself, which beats
/// `protocol.allow=never`. With `GIT_NO_LAZY_FETCH` taken out by a
/// script (a git older than 2.44 does not know it), the partial clone
/// still fetches nothing.
#[test]
fn a_partial_clone_that_allows_its_own_protocol_fetches_nothing() {
    let repo = Repo::new("hostile-lazy-allowed");
    let clone = partial_clone(&repo);
    assert!(
        repo.plain_git_in(&clone, &["config", "protocol.file.allow", "always"])
            .status
            .success()
    );
    let ask = |git: &Git| {
        let root = git.root(&clone).unwrap();
        drop(git.changes(&root));
    };
    let old_git = "unset GIT_NO_LAZY_FETCH; exec git \"$@\"";
    let leaky = format!("unset GIT_ALLOW_PROTOCOL; {old_git}");
    ask(&repo.fake_git(&leaky, ROOM));
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::from(["uploadpack".to_owned()]),
        "the trap is live"
    );
    ask(&repo.fake_git(old_git, ROOM));
    assert_eq!(markers_taken(&repo), BTreeSet::new(), "nothing fetched");
}

#[test]
fn a_submodule_is_not_looked_into_so_its_own_filter_is_not_run() {
    let repo = Repo::new("hostile-submodule");
    let inner = repo.other_repository(
        "inner",
        &[
            (".gitattributes", "f.txt filter=inner_drv\n"),
            ("f.txt", "aaaa\n"),
        ],
    );
    repo.git(&["submodule", "add", "-q", inner.to_str().unwrap(), "sub"]);
    repo.commit_all("with a submodule");
    let sub = repo.root().join("sub");
    let clean = payload(&repo, "submodule");
    assert!(
        repo.plain_git_in(&sub, &["config", "filter.inner_drv.clean", &clean])
            .status
            .success()
    );
    std::fs::write(sub.join("f.txt"), "bbbb\n").unwrap();
    drop(repo.plain_git_in(repo.root(), &["status"]));
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::from(["submodule".to_owned()]),
        "the trap is live"
    );

    let (changes, failed) = ask_everything(&repo, &repo.git_root());
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::new(),
        "Flux ran nothing in the submodule"
    );
    assert_eq!(failed, []);
    assert!(
        changes.files.is_empty(),
        "git was not asked to look inside it"
    );
}

/// A submodule with a new commit is listed, and its diff asked; it is
/// dirty inside too, with a filter of its own on the changed file.
/// The diff does not look inside, so the filter does not run.
#[test]
fn a_submodule_s_diff_does_not_look_inside_so_its_own_filter_is_not_run() {
    let repo = Repo::new("hostile-submodule-diff");
    let inner = repo.other_repository(
        "inner",
        &[
            (".gitattributes", "f.txt filter=inner_drv\n"),
            ("f.txt", "aaaa\n"),
        ],
    );
    repo.git(&["submodule", "add", "-q", inner.to_str().unwrap(), "sub"]);
    repo.commit_all("with a submodule");
    let sub = repo.root().join("sub");
    let in_sub = |args: &[&str]| assert!(repo.plain_git_in(&sub, args).status.success());
    in_sub(&["commit", "-q", "--allow-empty", "-m", "two"]);
    in_sub(&[
        "config",
        "filter.inner_drv.clean",
        &payload(&repo, "submodule"),
    ]);
    std::fs::write(sub.join("f.txt"), "bbbb\n").unwrap();
    drop(repo.plain_git_in(repo.root(), &["diff", "--submodule=short", "--", "sub"]));
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::from(["submodule".to_owned()]),
        "the trap is live"
    );

    let (changes, failed) = ask_everything(&repo, &repo.git_root());
    assert_eq!(failed, []);
    let listed: Vec<String> = changes
        .files
        .iter()
        .map(|file| file.entry.path.shown())
        .collect();
    assert_eq!(listed, ["sub"], "its diff was asked");
    assert_eq!(
        markers_taken(&repo),
        BTreeSet::new(),
        "Flux ran nothing in the submodule"
    );
}
