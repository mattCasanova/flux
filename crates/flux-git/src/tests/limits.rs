//! How a call of git ends: given up at its time limit, cut at its
//! cap, failed, not found, or answered; and what each call carries.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use flux_work::Cancel;

use super::repo::{ROOM, Repo};
use crate::AskError;
use crate::ask::{Call, Git};
use crate::calls::Side;
use flux_changes::records::End;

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
    // Given its whole limit, then killed and waited for, not left to
    // sleep its thirty seconds.
    let took = started.elapsed();
    assert!(took >= limit && took < Duration::from_secs(5), "{took:?}");
}

#[test]
fn what_git_prints_past_the_cap_is_cut_and_said() {
    let repo = Repo::new("ask-cap");
    let git = repo
        .fake_git("head -c 100000 /dev/zero", ROOM)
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

/// Whether the process `pid` is there, ended or not (a zombie is):
/// asked of the shell's `kill -0`.
fn is_there(pid: &str) -> bool {
    std::process::Command::new("/bin/sh")
        .args(["-c", &format!("kill -0 {pid} 2>/dev/null")])
        .status()
        .unwrap()
        .success()
}

/// A git that `pid` names, once it has started: the fake writes its
/// own pid there, then sleeps thirty seconds as that process.
pub(super) fn sleeping_git(repo: &Repo, limit: Duration) -> (Git, PathBuf) {
    let pid = repo.dir().join("pid");
    let script = format!(
        "echo $$ > '{}.part'; mv '{0}.part' '{0}'; exec sleep 30",
        pid.display()
    );
    (repo.fake_git(&script, limit), pid)
}

/// The process the fake ran as is gone once the call returns: killed,
/// and reaped, not left a zombie.
pub(super) fn is_gone(pid_file: &std::path::Path) -> bool {
    let pid = std::fs::read_to_string(pid_file).unwrap();
    !is_there(pid.trim())
}

#[test]
fn a_git_stopped_at_its_limit_is_killed_and_reaped() {
    let repo = Repo::new("ask-reaped");
    let (git, pid) = sleeping_git(&repo, Duration::from_secs(3));
    let error = git.root(repo.root()).unwrap_err();
    assert!(matches!(error, AskError::TimedOut { .. }), "{error:?}");
    assert!(is_gone(&pid));
}

/// A call whose `Cancel` is set before it starts runs no git: it
/// does not even look for the program, which is not there.
#[test]
fn a_cancelled_call_starts_no_git() {
    let repo = Repo::new("ask-cancelled-first");
    let cancel = Cancel::default();
    cancel.cancel();
    let missing = PathBuf::from("/nonexistent/flux-test/git");
    let git = Git::with_program(missing, ROOM).cancelled_by(cancel);
    assert_eq!(git.root(repo.root()).unwrap_err(), AskError::Cancelled);
}

/// A git whose `Cancel` is set while it runs is killed and reaped at
/// the cancel: not left to sleep its thirty seconds, nor given its
/// time limit.
#[test]
fn a_git_cancelled_while_it_runs_is_stopped() {
    let repo = Repo::new("ask-cancelled-running");
    let (git, pid) = sleeping_git(&repo, ROOM);
    let cancel = Cancel::default();
    let git = git.cancelled_by(cancel.clone());
    let started = pid.clone();
    let canceller = std::thread::spawn(move || {
        let began = Instant::now();
        while !started.exists() && began.elapsed() < ROOM {
            std::thread::yield_now();
        }
        cancel.cancel();
    });
    let began = Instant::now();
    let error = git.root(repo.root()).unwrap_err();
    canceller.join().unwrap();
    assert_eq!(error, AskError::Cancelled);
    assert!(
        began.elapsed() < Duration::from_secs(5),
        "{:?}",
        began.elapsed()
    );
    assert!(is_gone(&pid));
}

/// rev-parse failing for another reason than "not a git repository"
/// is that failure, not "no repository".
#[test]
fn a_root_git_could_not_find_for_another_reason_is_its_failure() {
    let repo = Repo::new("ask-root-fails");
    let git = repo.fake_git("echo 'fatal: other' >&2; exit 128", ROOM);
    assert_eq!(
        git.root(repo.root()).unwrap_err(),
        AskError::Failed {
            what: "git rev-parse",
            code: Some(128),
            stderr: "fatal: other".to_owned(),
        }
    );
}

/// A root line git printed past the cap is not taken: the cut may
/// have fallen just after a newline, inside a longer path.
#[test]
fn a_root_cut_at_the_cap_is_not_read() {
    let repo = Repo::new("ask-root-cut");
    let git = repo.fake_git("printf '/a\\n/b\\n'", ROOM).most_output(3);
    let error = git.root(repo.root()).unwrap_err();
    assert!(matches!(error, AskError::Unread(_)), "{error:?}");
}

/// The cap is 8 MiB: two are read whole.
#[test]
fn what_git_prints_under_the_cap_is_read_whole() {
    let repo = Repo::new("ask-under-cap");
    let git = repo.fake_git("head -c 2097152 /dev/zero", ROOM);
    let reply = git.ask(&any_call(repo.root())).unwrap();
    assert_eq!((reply.out.len(), reply.end), (2_097_152, End::Whole));
}

/// 64 KiB of what git said on stderr is kept: a line that says why
/// it failed is found after two of them.
#[test]
fn why_git_failed_is_found_after_much_else_it_said() {
    let repo = Repo::new("ask-late-fatal");
    let git = repo.fake_git(
        "head -c 2048 /dev/zero | tr '\\0' x >&2; echo >&2; echo 'fatal: late' >&2; exit 1",
        ROOM,
    );
    let error = git.ask(&any_call(repo.root())).unwrap_err();
    let AskError::Failed { stderr, .. } = error else {
        panic!("{error:?}")
    };
    assert_eq!(stderr, "fatal: late");
}

#[test]
fn a_failure_is_its_exit_code_and_the_first_line_it_said() {
    let repo = Repo::new("ask-fails");
    let git = repo.fake_git("echo out; echo >&2; echo 'warning: first' >&2; echo 'fatal: no good  ' >&2; echo more >&2; exit 3", ROOM);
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
    let killed = repo.fake_git("kill -9 $$", ROOM);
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

/// The settings every call carries, written out: a line taken from
/// `ask/guards.rs` is a line this list still asks for.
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
pub(super) const ENV: [&str; 10] = [
    "GIT_OPTIONAL_LOCKS=0",
    "GIT_TERMINAL_PROMPT=0",
    "GIT_PAGER=cat",
    "GIT_NO_LAZY_FETCH=1",
    "GIT_ALLOW_PROTOCOL=no_protocol",
    "GIT_LITERAL_PATHSPECS=1",
    "LC_ALL=C",
    "GIT_TRACE2=0",
    "GIT_TRACE2_EVENT=0",
    "GIT_TRACE2_PERF=0",
];

#[test]
fn every_call_carries_the_settings_that_keep_programs_from_running() {
    let repo = Repo::new("ask-settings");
    let git = repo.recording_git();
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
    let calls = repo.recorded();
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

#[test]
fn a_filter_list_that_is_cut_or_holds_a_name_with_an_equals_sign_is_refused() {
    let repo = Repo::new("ask-filters");
    let listing = r"printf 'local\0filter.a=b.clean\0'";
    let git = repo.fake_git(listing, ROOM);
    let refused = git.status(&repo.git_root()).unwrap_err();
    assert_eq!(refused, AskError::OddFilter("a=b".to_owned()));
    assert!(refused.to_string().contains("cannot turn off"));
    let cut = git.most_output(10).status(&repo.git_root()).unwrap_err();
    let AskError::Unread(unread) = cut else {
        panic!("{cut:?}")
    };
    assert_eq!(unread.why, "more filter drivers than Flux reads");
}
