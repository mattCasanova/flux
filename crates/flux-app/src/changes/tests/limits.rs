//! How a call of git ends: given up at its time limit, cut at its
//! cap, failed, not found, or answered; and what each call carries.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::repo::Repo;
use crate::changes::AskError;
use crate::changes::ask::{self, Call, Git};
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
        repo.flux_git().root(&repo.root().join("a/b")).unwrap(),
        repo.root()
    );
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
    let status = git.status(repo.root()).unwrap();
    assert_eq!(status.entries.len(), 3);
    for entry in &status.entries {
        let diff = git.diff(repo.root(), entry, Side::Tree).unwrap();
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
    let status = repo.flux_git().status(repo.root()).unwrap();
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

#[test]
fn every_call_carries_the_settings_that_keep_programs_from_running() {
    let repo = Repo::new("ask-settings");
    let calls = repo.dir().join("calls");
    let script = format!(
        "for a in \"$@\"; do printf '%s\\n' \"$a\"; done >> '{0}'; echo --env-- >> '{0}'; env >> '{0}'; echo --end-- >> '{0}'",
        calls.display()
    );
    let git = repo.fake_git(&script, Duration::from_secs(5));
    drop(git.root(repo.root()));
    drop(git.status(repo.root()));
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
    for setting in ask::SETTINGS {
        prefix.extend(["-c".to_owned(), (*setting).to_owned()]);
    }
    let calls = recorded(&repo);
    let commands: Vec<&str> = calls
        .iter()
        .map(|(args, _)| args[prefix.len()].as_str())
        .collect();
    assert_eq!(commands, ["rev-parse", "config", "status", "-c"]);
    for (args, env) in &calls {
        assert_eq!(args[..prefix.len()], prefix[..]);
        for (key, value) in ask::ENV {
            assert!(env.contains(&format!("{key}={value}")), "{key} in {env:?}");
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
    let git = repo.fake_git(listing, Duration::from_secs(5));
    let refused = git.status(repo.root()).unwrap_err();
    assert_eq!(refused, AskError::OddFilter("a=b".to_owned()));
    assert!(refused.to_string().contains("cannot turn off"));
    let cut = git.most_output(10).status(repo.root()).unwrap_err();
    let AskError::Unread(unread) = cut else {
        panic!("{cut:?}")
    };
    assert_eq!(unread.why, "more filter drivers than Flux reads");
}
