use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use flux_git::{Asked, Git, Totals, Unasked};

use crate::repo::{Repo, write_program};

// A program a repository's config may name: run with a way in as its
// first word, it leaves a file named for that way in the scratch folder.
fn payload(repo: &Repo, way: &str) -> String {
    let script = repo.dir().join("payload");
    if !script.exists() {
        let marker = repo.dir().join("marker-");
        let text = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\"$1\"\nexit 0\n",
            marker.display()
        );
        write_program(&script, &text);
    }
    format!("{} {way}", script.display())
}

// The ways in that were taken since the last look.
fn markers_taken(repo: &Repo) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for file in fs::read_dir(repo.dir()).expect("the folder") {
        let file = file.expect("a file");
        let name = file.file_name().into_string().expect("text");
        if let Some(way) = name.strip_prefix("marker-") {
            found.insert(way.to_owned());
            fs::remove_file(file.path()).expect("the marker goes");
        }
    }
    found
}

fn ways(ways: &[&str]) -> BTreeSet<String> {
    ways.iter().map(|way| (*way).to_owned()).collect()
}

// A new time and the same bytes: git must read the file to know whether it
// changed, and then writes what it found to the index.
fn touch_back(file: &Path, hours: u64) {
    let earlier = SystemTime::now() - Duration::from_secs(3600 * hours);
    let file = fs::File::options()
        .write(true)
        .open(file)
        .expect("the file");
    file.set_modified(earlier).expect("its time is set");
}

fn index(repo: &Repo) -> Vec<u8> {
    fs::read(repo.root().join(".git/index")).expect("the index")
}

const WAYS_IN: [&str; 4] = [
    // `core.fsmonitor`: status and diff start it.
    "fsmonitor",
    // A clean filter: run to compare a changed file with the index.
    "clean",
    // A long-running filter process, the same.
    "process",
    // `.git/hooks/post-index-change`: run when the index is written.
    "hook",
];

fn set_the_hook(repo: &Repo) {
    let hook = repo.root().join(".git/hooks/post-index-change");
    fs::create_dir_all(hook.parent().expect("its folder")).expect("a folder");
    let text = format!("#!/bin/sh\n{}\n", payload(repo, "hook"));
    write_program(&hook, &text);
}

fn set_the_traps(repo: &Repo) {
    let attributes = "clean.txt filter=clean_drv\nprocess.txt filter=process_drv\n";
    repo.write(".gitattributes", attributes);
    for name in ["clean", "process", "plain", "touched"] {
        repo.write(format!("{name}.txt"), "aaaa\n");
    }
    repo.commit_all("before the traps");
    // The same size, so git must read them to know they changed.
    for name in ["clean", "process", "plain"] {
        repo.write(format!("{name}.txt"), "bbbb\n");
    }
    // Set last: from here, git as the test's hands sets them off.
    let config = [
        ("core.fsmonitor", "fsmonitor"),
        ("filter.clean_drv.clean", "clean"),
        ("filter.process_drv.process", "process"),
    ];
    for (key, way) in config {
        repo.git(&["config", key, &payload(repo, way)]);
    }
    set_the_hook(repo);
}

// What a person's prompt or editor runs sets each one off: a repository
// that is only looked at.
fn set_off_every_trap(repo: &Repo) {
    touch_back(&repo.root().join("touched.txt"), 1);
    let as_a_prompt_would: [&[&str]; 3] = [
        // First, for after another's refresh nothing would be written;
        // and with the process filter off, which would end git before it
        // writes.
        &[
            "-c",
            "filter.process_drv.process=",
            "diff",
            "--",
            "touched.txt",
        ],
        &["diff", "--", "plain.txt"],
        &["status"],
    ];
    for arguments in as_a_prompt_would {
        drop(repo.try_git_in(repo.root(), arguments));
    }
    assert_eq!(markers_taken(repo), ways(&WAYS_IN), "every trap is live");
}

#[test]
fn no_program_a_repository_names_is_run_and_nothing_is_written() {
    let repo = Repo::new();
    set_the_traps(&repo);
    set_off_every_trap(&repo);
    for name in ["touched", "clean", "process"] {
        touch_back(&repo.root().join(format!("{name}.txt")), 2);
    }
    let before = index(&repo);
    let changes = repo.flux_git().changes(repo.root());
    assert_eq!(markers_taken(&repo), ways(&[]), "Flux ran none of them");
    // The three files changed, a line each way.
    let three = Totals {
        files: 3,
        added: 3,
        removed: 3,
        is_short: false,
    };
    assert_eq!(changes, Ok(Some(three)));
    assert!(before == index(&repo), "the index is as it was");
}

// Flux's git, with one of its guards taken out by a script in its place.
fn flux_git_without_locks(repo: &Repo, hooks_too: bool) -> Git {
    let hooks = if hooks_too {
        "core.hooksPath=/dev/null) a=flux.test.dropped=hooks ;;"
    } else {
        ""
    };
    let script = format!(
        "for a do\n  shift\n  case \"$a\" in {hooks} *) ;; esac\n  set -- \"$@\" \"$a\"\ndone\nunset GIT_OPTIONAL_LOCKS\nexec git \"$@\""
    );
    repo.fake_git(&script)
}

// Two guards keep a hook from running: no index is written, and hooks are
// looked for nowhere. Each is shown to hold without the other.
#[test]
fn a_hook_does_not_run_even_where_flux_s_git_writes_the_index() {
    let repo = Repo::new();
    repo.write("f.txt", "aaaa\n");
    repo.commit_all("one");
    set_the_hook(&repo);
    let file = repo.root().join("f.txt");

    // Both guards out: the index is written, and the hook runs. The trap
    // is live for a call Flux makes.
    touch_back(&file, 1);
    let before = index(&repo);
    let unguarded = flux_git_without_locks(&repo, true).changes(repo.root());
    assert!(unguarded.is_ok(), "{unguarded:?}");
    assert!(before != index(&repo), "git rewrote the index");
    assert_eq!(markers_taken(&repo), ways(&["hook"]));

    // `core.hooksPath=/dev/null` alone keeps it from running.
    touch_back(&file, 2);
    let then = index(&repo);
    let half_guarded = flux_git_without_locks(&repo, false).changes(repo.root());
    assert!(half_guarded.is_ok(), "{half_guarded:?}");
    assert!(then != index(&repo), "git rewrote the index");
    assert_eq!(markers_taken(&repo), ways(&[]), "no hook ran");
}

// A clone that lacks its files' contents, whose fetch of them runs a
// program its config names.
fn partial_clone(repo: &Repo) -> PathBuf {
    repo.write("f.txt", "aaaa\n");
    repo.commit_all("one");
    repo.git(&["config", "uploadpack.allowFilter", "true"]);
    let source = format!("file://{}", repo.root().display());
    let clone = repo.dir().join("clone");
    let how = ["clone", "-q", "--filter=blob:none", "--no-checkout"];
    repo.git_in(repo.dir(), &[&how[..], &[&source, "clone"]].concat());
    repo.git_in(&clone, &["reset", "-q"]);
    fs::write(clone.join("f.txt"), "bbbb\n").expect("a file");
    let uploadpack = payload(repo, "uploadpack");
    repo.git_in(&clone, &["config", "remote.origin.uploadpack", &uploadpack]);
    drop(repo.try_git_in(&clone, &["diff"]));
    assert_eq!(
        markers_taken(repo),
        ways(&["uploadpack"]),
        "the trap is live"
    );
    clone
}

#[test]
fn a_partial_clone_fetches_nothing_so_runs_nothing() {
    let repo = Repo::new();
    let clone = partial_clone(&repo);
    let counts = repo.flux_git().changes(&clone);
    assert_eq!(markers_taken(&repo), ways(&[]), "Flux fetched nothing");
    let refused = Unasked::Failed {
        what: Asked::Counts,
        code: 128_i32,
    };
    assert_eq!(counts, Err(refused));
}

// Its own config allows the protocol, which outranks `protocol.allow`: what
// holds then is the environment, on a git too old to know
// `GIT_NO_LAZY_FETCH` as well.
#[test]
fn a_partial_clone_that_allows_its_own_protocol_fetches_nothing() {
    let repo = Repo::new();
    let clone = partial_clone(&repo);
    repo.git_in(&clone, &["config", "protocol.file.allow", "always"]);
    let old_git = "unset GIT_NO_LAZY_FETCH; exec git \"$@\"";
    let leaky = format!("unset GIT_ALLOW_PROTOCOL; {old_git}");
    let leaked = repo.fake_git(&leaky).changes(&clone);
    assert!(leaked.is_err(), "{leaked:?}");
    assert_eq!(
        markers_taken(&repo),
        ways(&["uploadpack"]),
        "the trap is live"
    );
    let held = repo.fake_git(old_git).changes(&clone);
    assert!(held.is_err(), "{held:?}");
    assert_eq!(markers_taken(&repo), ways(&[]), "nothing fetched");
}

// git would run in a submodule under the submodule's own config, which no
// setting of Flux's reaches.
#[test]
fn a_submodule_is_not_looked_into_so_its_own_filter_is_not_run() {
    let repo = Repo::new();
    let files = [
        (".gitattributes", "f.txt filter=inner_drv\n"),
        ("f.txt", "aaaa\n"),
    ];
    let inner = repo.other_repository("inner", &files);
    let inner = inner.to_str().expect("text");
    repo.git(&["submodule", "add", "-q", inner, "sub"]);
    repo.commit_all("with a submodule");
    let sub = repo.root().join("sub");
    let trap = payload(&repo, "submodule");
    repo.git_in(&sub, &["config", "filter.inner_drv.clean", &trap]);
    fs::write(sub.join("f.txt"), "bbbb\n").expect("a file");
    drop(repo.try_git_in(repo.root(), &["status"]));
    assert_eq!(
        markers_taken(&repo),
        ways(&["submodule"]),
        "the trap is live"
    );

    let changes = repo.flux_git().changes(repo.root());
    assert_eq!(markers_taken(&repo), ways(&[]), "nothing ran in it");
    assert_eq!(changes, Ok(Some(Totals::default())));
}

#[test]
fn a_filter_whose_name_cannot_be_turned_off_has_git_asked_no_more() {
    let repo = Repo::new();
    repo.write(".gitattributes", "f.txt filter=a=b\n");
    repo.write("f.txt", "aaaa\n");
    repo.commit_all("one");
    repo.write("f.txt", "bbbb\n");
    repo.git(&["config", "filter.a=b.clean", &payload(&repo, "odd")]);
    drop(repo.try_git_in(repo.root(), &["status"]));
    assert_eq!(markers_taken(&repo), ways(&["odd"]), "the trap is live");
    assert_eq!(
        repo.flux_git().changes(repo.root()),
        Err(Unasked::OddFilter)
    );
    assert_eq!(markers_taken(&repo), ways(&[]));
}

fn names(environment: &[String]) -> BTreeSet<&str> {
    let names = environment.iter().filter_map(|line| line.split_once('='));
    names.map(|(name, _)| name).collect()
}

// Flux may be started from a git hook, or by a person who has pointed git
// somewhere: none of that is for a git Flux starts.
#[test]
fn every_call_carries_the_settings_and_none_of_git_s_names_but_those_kept() {
    let repo = Repo::new();
    repo.write("f.txt", "1\n");
    repo.commit_all("one");
    repo.write("f.txt", "1\n2\n");
    let other = repo.other_repository("other", &[("g.txt", "1\n")]);
    let others_git = other.join(".git");
    let started_with: [(&str, &OsStr); 7] = [
        ("GIT_DIR", others_git.as_os_str()),
        ("GIT_WORK_TREE", other.as_os_str()),
        ("GIT_INDEX_FILE", OsStr::new("/dev/null")),
        ("GIT_CONFIG_COUNT", OsStr::new("1")),
        ("GIT_CONFIG_KEY_0", OsStr::new("core.fsmonitor")),
        ("GIT_CONFIG_VALUE_0", OsStr::new("/no/such/program")),
        ("GIT_A_NAME_GIT_ADDS_NEXT_YEAR", OsStr::new("1")),
    ];
    let changes = repo.recording_git(&started_with).changes(repo.root());
    // Of this repository, not the one `GIT_DIR` named.
    let one_line = Totals {
        files: 1,
        added: 1,
        removed: 0,
        is_short: false,
    };
    assert_eq!(changes, Ok(Some(one_line)));
    let calls = repo.recorded();
    let asked: Vec<&str> = calls
        .iter()
        .filter_map(|(arguments, _)| {
            let words = ["rev-parse", "config", "status", "diff", "diff-files"];
            words
                .into_iter()
                .find(|word| arguments.iter().any(|argument| argument == word))
        })
        .collect();
    assert_eq!(
        asked,
        ["rev-parse", "config", "status", "diff", "diff-files"]
    );
    for (arguments, environment) in &calls {
        carries_the_guards(arguments, environment);
    }
}

fn carries_the_guards(arguments: &[String], environment: &[String]) {
    let of_gits = [
        "GIT_ALLOW_PROTOCOL",
        "GIT_CEILING_DIRECTORIES",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_SYSTEM",
        "GIT_LITERAL_PATHSPECS",
        "GIT_NO_LAZY_FETCH",
        "GIT_OPTIONAL_LOCKS",
        "GIT_PAGER",
        "GIT_TERMINAL_PROMPT",
        "GIT_TRACE2",
        "GIT_TRACE2_EVENT",
        "GIT_TRACE2_PERF",
    ];
    let gits: BTreeSet<&str> = names(environment)
        .into_iter()
        .filter(|name| name.starts_with("GIT_"))
        .collect();
    assert_eq!(gits, of_gits.into(), "{arguments:?}");
    assert!(environment.iter().any(|line| line == "LC_ALL=C"));
    let settings = [
        "core.fsmonitor=false",
        "core.hooksPath=/dev/null",
        "diff.external=",
        "core.untrackedCache=false",
        "protocol.allow=never",
        "safe.bareRepository=explicit",
    ];
    for setting in settings {
        let at = arguments.iter().position(|argument| argument == setting);
        let before = at.and_then(|at| arguments.get(at.checked_sub(1)?));
        assert_eq!(before.map(String::as_str), Some("-c"), "{setting}");
    }
    assert_eq!(arguments.first().map(String::as_str), Some("-C"));
}

// A person's own config may write a trace of every git to a file: none is
// written of a git they did not run.
#[test]
fn a_trace_file_flux_was_started_with_is_not_written() {
    let repo = Repo::new();
    repo.write("f.txt", "1\n");
    repo.commit_all("one");
    let trace = repo.dir().join("trace");
    let started_with: [(&str, &OsStr); 3] = [
        ("GIT_TRACE", trace.as_os_str()),
        ("GIT_TRACE2", trace.as_os_str()),
        ("GIT_TRACE2_EVENT", trace.as_os_str()),
    ];
    let git = repo.flux_git_started_with(&started_with);
    assert_eq!(git.changes(repo.root()), Ok(Some(Totals::default())));
    assert!(!trace.exists());
}
