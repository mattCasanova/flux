//! How a call of git ends: given up at its time limit, cut at its
//! cap, failed, not found, or answered; and what each call carries.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::repo::Repo;
use crate::changes::AskError;
use crate::changes::ask::{Call, Git};
use crate::changes::calls::Side;
use crate::changes::records::End;

/// A call of nothing in particular, for a fake git that ignores it.
fn any_call(dir: &std::path::Path) -> Call<'_> {
    Call {
        what: "git test",
        dir,
        args: Vec::new(),
        filters_off: &[],
        also_fine: &[],
    }
}

#[test]
fn a_git_that_hangs_is_stopped_at_its_time_limit() {
    let repo = Repo::new("ask-hangs");
    let limit = Duration::from_millis(300);
    let git = repo.fake_git("exec sleep 30", limit);
    let started = Instant::now();
    let error = git.root(repo.root()).unwrap_err();
    assert_eq!(
        error,
        AskError::TimedOut {
            what: "git rev-parse",
            limit
        }
    );
    // Killed and waited for, not left to sleep its thirty seconds.
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn what_git_prints_past_the_cap_is_cut_and_said() {
    let repo = Repo::new("ask-cap");
    let git = repo
        .fake_git("head -c 100000 /dev/zero", Duration::from_secs(5))
        .most_output(1000);
    let reply = git.ask(&any_call(repo.root())).unwrap();
    assert_eq!((reply.out.len(), reply.end), (1000, End::Cut));
    // One that would never stop is stopped at the cap, not the limit.
    let git = repo
        .fake_git("exec yes", Duration::from_secs(30))
        .most_output(1000);
    let started = Instant::now();
    assert_eq!(git.ask(&any_call(repo.root())).unwrap().end, End::Cut);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn a_failure_is_its_exit_code_and_the_first_line_it_said() {
    let repo = Repo::new("ask-fails");
    let git = repo.fake_git("echo out; echo >&2; echo 'warning: first' >&2; echo 'fatal: no good  ' >&2; echo more >&2; exit 3", Duration::from_secs(5));
    assert_eq!(
        git.ask(&any_call(repo.root())).unwrap_err(),
        AskError::Failed {
            what: "git test",
            code: Some(3),
            stderr: "fatal: no good".to_owned(),
        }
    );
    let mut differs = any_call(repo.root());
    differs.also_fine = &[3];
    assert_eq!(git.ask(&differs).unwrap().out, b"out\n");
    let killed = repo.fake_git("kill -9 $$", Duration::from_secs(5));
    let error = killed.ask(&any_call(repo.root())).unwrap_err();
    assert_eq!(
        error,
        AskError::Failed {
            what: "git test",
            code: None,
            stderr: String::new(),
        }
    );
    assert_eq!(error.to_string(), "git test was ended by a signal");
}

#[test]
fn no_git_and_no_repository_are_each_said_as_such() {
    let repo = Repo::new("ask-none");
    let missing = PathBuf::from("/nonexistent/flux-test/git");
    let none = Git::with_program(missing.clone(), Duration::from_secs(5));
    assert_eq!(
        none.root(repo.root()).unwrap_err(),
        AskError::NoGit(missing)
    );
    let plain = repo.dir().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let error = repo.flux_git().root(&plain).unwrap_err();
    assert_eq!(error, AskError::NotARepository(plain.clone()));
    assert_eq!(
        error.to_string(),
        format!("{} is not in a git repository", plain.display())
    );
}

#[test]
fn the_root_is_found_from_a_folder_deep_inside() {
    let repo = Repo::new("ask-root");
    repo.write("a/b/c.txt", "c\n");
    assert_eq!(
        repo.flux_git()
            .root(&repo.root().join("a/b"))
            .unwrap()
            .path(),
        repo.root()
    );
}

/// A repository whose `core.worktree` names another folder: git
/// would list that folder's files, and show their insides. Its root
/// is refused, and the error names both folders.
#[test]
fn a_work_tree_that_does_not_hold_the_folder_is_refused() {
    let repo = Repo::new("ask-worktree");
    let elsewhere = repo.dir().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("secret.txt"), "secret\n").unwrap();
    let path = elsewhere.to_str().unwrap();
    repo.git(&["config", "core.worktree", path]);
    let error = repo.flux_git().root(repo.root()).unwrap_err();
    assert_eq!(
        error,
        AskError::RootElsewhere {
            folder: repo.root().to_path_buf(),
            root: elsewhere.clone(),
        }
    );
    assert_eq!(
        error.to_string(),
        format!(
            "git gives {path} as the work tree of {}, which is not in it",
            repo.root().display()
        )
    );
}

/// git gives the root with links resolved; a folder reached through
/// a link is still in it.
#[test]
fn a_folder_reached_through_a_link_is_in_its_root() {
    let repo = Repo::new("ask-link");
    repo.write("a/f.txt", "f\n");
    let link = repo.dir().join("link");
    std::os::unix::fs::symlink(repo.root(), &link).unwrap();
    let root = repo.flux_git().root(&link.join("a")).unwrap();
    assert_eq!(root.path(), repo.root());
}

#[test]
fn a_path_that_starts_with_a_dash_is_a_path_and_not_an_option() {
    let repo = Repo::new("ask-dash");
    for name in ["--output=written", "-n", "*"] {
        repo.write(name, "before\n");
    }
    repo.commit_all("names like options");
    for name in ["--output=written", "-n", "*"] {
        repo.write(name, "after\n");
    }
    let git = repo.flux_git();
    let status = git.status(&repo.git_root()).unwrap();
    assert_eq!(status.entries.len(), 3);
    for entry in &status.entries {
        let diff = git.diff(&repo.git_root(), entry, Side::Tree).unwrap();
        assert_eq!((diff.added, diff.removed), (1, 1), "{}", entry.path.shown());
    }
    assert!(
        !repo.root().join("written").exists(),
        "--output was not taken as an option"
    );
}

#[test]
fn more_than_a_socket_holds_is_read_while_git_runs() {
    let repo = Repo::new("ask-many");
    let long = "a-long-name-so-that-git-has-much-to-say-about-each-file-".repeat(2);
    for n in 0..3000 {
        repo.write(format!("{long}{n}"), "");
    }
    let status = repo.flux_git().status(&repo.git_root()).unwrap();
    assert_eq!(status.entries.len(), 3000);
}

/// What a recording git was handed: its arguments, and its
/// environment as `KEY=value` lines.
fn recorded(repo: &Repo) -> Vec<(Vec<String>, Vec<String>)> {
    let text = std::fs::read_to_string(repo.dir().join("calls")).unwrap();
    text.split("--end--\n")
        .filter(|call| !call.is_empty())
        .map(|call| {
            let (args, env) = call.split_once("--env--\n").unwrap();
            (
                args.lines().map(str::to_owned).collect(),
                env.lines().map(str::to_owned).collect(),
            )
        })
        .collect()
}

/// The settings every call carries, written out: a line taken from
/// `ask.rs` is a line this list still asks for.
const SETTINGS: [&str; 9] = [
    "core.fsmonitor=false",
    "core.hooksPath=/dev/null",
    "diff.external=",
    "core.untrackedCache=false",
    "protocol.allow=never",
    "safe.bareRepository=explicit",
    "core.quotepath=false",
    "core.pager=cat",
    "diff.suppressBlankEmpty=false",
];

/// The environment every call sets, written out.
const ENV: [&str; 6] = [
    "GIT_OPTIONAL_LOCKS=0",
    "GIT_TERMINAL_PROMPT=0",
    "GIT_PAGER=cat",
    "GIT_NO_LAZY_FETCH=1",
    "GIT_LITERAL_PATHSPECS=1",
    "LC_ALL=C",
];

/// The environment every call takes off, written out.
const UNSET: [&str; 16] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_EXTERNAL_DIFF",
    "GIT_DIFF_OPTS",
    "GIT_ATTR_SOURCE",
    "GIT_TRACE",
    "GIT_TRACE2",
    "GIT_TRACE2_EVENT",
    "GIT_TRACE2_PERF",
];

/// A fake git that writes down each call it is handed.
fn recording_git(repo: &Repo) -> Git {
    let calls = repo.dir().join("calls");
    let script = format!(
        "for a in \"$@\"; do printf '%s\\n' \"$a\"; done >> '{0}'; echo --env-- >> '{0}'; env >> '{0}'; echo --end-- >> '{0}'",
        calls.display()
    );
    repo.fake_git(&script, Duration::from_secs(5))
}

#[test]
fn every_call_carries_the_settings_that_keep_programs_from_running() {
    let repo = Repo::new("ask-settings");
    let git = recording_git(&repo);
    drop(git.root(repo.root()));
    drop(git.status(&repo.git_root()));
    let off = [OsString::from("with.dots")];
    let mut call = any_call(repo.root());
    call.filters_off = &off;
    call.args = vec![OsString::from("status")];
    git.ask(&call).unwrap();
    let mut prefix = vec![
        "-C".to_owned(),
        repo.root().display().to_string(),
        "--no-pager".to_owned(),
    ];
    for setting in SETTINGS {
        prefix.extend(["-c".to_owned(), setting.to_owned()]);
    }
    let calls = recorded(&repo);
    let commands: Vec<&str> = calls
        .iter()
        .map(|(args, _)| args[prefix.len()].as_str())
        .collect();
    assert_eq!(commands, ["rev-parse", "config", "status", "-c"]);
    for (args, env) in &calls {
        assert_eq!(args[..prefix.len()], prefix[..]);
        for setting in ENV {
            assert!(
                env.iter().any(|line| line == setting),
                "{setting} in {env:?}"
            );
        }
    }
    let filters: Vec<String> = ["clean=", "smudge=", "process=", "required=false"]
        .iter()
        .flat_map(|setting| ["-c".to_owned(), format!("filter.with.dots.{setting}")])
        .chain(["status".to_owned()])
        .collect();
    assert_eq!(calls[3].0[prefix.len()..], filters[..]);
}

/// Each name Flux takes off, set in the environment it was started
/// with, reaches no call of git.
#[test]
fn no_variable_flux_takes_off_reaches_git() {
    let repo = Repo::new("ask-unset");
    let git = UNSET.iter().fold(recording_git(&repo), |git, name| {
        git.env(*name, "/flux-test/inherited")
    });
    drop(git.root(repo.root()));
    drop(git.status(&repo.git_root()));
    let calls = recorded(&repo);
    assert_eq!(calls.len(), 3);
    for (_, env) in &calls {
        assert!(env.iter().any(|line| line.starts_with("HOME=")));
        let reached: Vec<&String> = env
            .iter()
            .filter(|line| {
                UNSET
                    .iter()
                    .any(|name| line.starts_with(&format!("{name}=")))
            })
            .collect();
        assert_eq!(reached, Vec::<&String>::new());
    }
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
    let leaky = repo.fake_git(&handed, Duration::from_secs(5));
    assert_eq!(shown(&leaky), ["elsewhere.txt", "here.txt"]);
}

#[test]
fn a_filter_list_that_is_cut_or_holds_a_name_with_an_equals_sign_is_refused() {
    let repo = Repo::new("ask-filters");
    let listing = r"printf 'local\0filter.a=b.clean\0'";
    let git = repo.fake_git(listing, Duration::from_secs(5));
    let refused = git.status(&repo.git_root()).unwrap_err();
    assert_eq!(refused, AskError::OddFilter("a=b".to_owned()));
    assert!(refused.to_string().contains("cannot turn off"));
    let cut = git.most_output(10).status(&repo.git_root()).unwrap_err();
    let AskError::Unread(unread) = cut else {
        panic!("{cut:?}")
    };
    assert_eq!(unread.why, "more filter drivers than Flux reads");
}
