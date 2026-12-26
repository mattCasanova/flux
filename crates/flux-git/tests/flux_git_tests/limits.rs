use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

use flux_git::{Asked, Patience, Totals, Unasked};

use crate::repo::{ROOM, Repo};

// A fake git that answers the first two calls as a repository with no
// filters would, and the rest by these lines of a `case`.
fn answering(repo: &Repo, rest: &str) -> String {
    format!(
        r#"case " $* " in
  *" rev-parse "*) echo '{}' ;;
  *" config "*) exit 1 ;;
{rest}
  *) ;;
esac"#,
        repo.root().display()
    )
}

fn is_there(pid: &str) -> bool {
    let asked = Command::new("/bin/kill").args(["-0", pid]).output();
    asked.expect("kill runs").status.success()
}

// Only a process that never goes is waited for this long.
fn is_gone(pid_file: &Path) -> bool {
    let pid = fs::read_to_string(pid_file).expect("the pid");
    (0_u32..200).any(|_| {
        let gone = !is_there(pid.trim());
        if !gone {
            thread::sleep(Duration::from_millis(50));
        }
        gone
    })
}

#[test]
fn a_git_that_hangs_is_stopped_at_its_limit_and_killed() {
    let repo = Repo::new();
    let pid_file = repo.dir().join("pid");
    let script = format!("echo $$ > '{}'; exec sleep 600", pid_file.display());
    let limit = Duration::from_millis(300);
    let patient = Patience {
        time: limit,
        ..ROOM
    };
    let git = repo.fake_git(&script).with_patience(patient);
    let timed_out = Unasked::TimedOut {
        what: Asked::Root,
        limit,
    };
    assert_eq!(git.changes(repo.root()), Err(timed_out));
    assert_eq!(
        timed_out.to_string(),
        "git rev-parse took longer than 300ms and was stopped"
    );
    assert!(is_gone(&pid_file), "the git that hung is still there");
}

// A git that prints without end is stopped at the cap, and what was read
// stands: a count that says there is more.
#[test]
fn what_git_prints_past_the_cap_is_cut_and_the_sums_say_so() {
    let repo = Repo::new();
    let pid_file = repo.dir().join("pid");
    let endless = format!(
        r#"  *" status "*) echo $$ > '{}'; while :; do printf '? one-more-file\000'; done ;;"#,
        pid_file.display()
    );
    let capped = Patience {
        output: 16 * 10 + 5,
        ..ROOM
    };
    let git = repo
        .fake_git(&answering(&repo, &endless))
        .with_patience(capped);
    let ten = Totals {
        files: 10,
        added: 0,
        removed: 0,
        is_short: true,
    };
    assert_eq!(git.changes(repo.root()), Ok(Some(ten)));
    assert!(is_gone(&pid_file), "the git that went on is still there");
}

// More than a socket holds: git is not held up writing it while Flux
// waits for it to end.
#[test]
fn far_more_than_a_socket_holds_is_read_while_git_runs() {
    let repo = Repo::new();
    let many = r#"  *" status "*) i=0; while [ $i -lt 40000 ]; do printf '? a-file-with-quite-a-long-name-%s\000' $i; i=$((i+1)); done ;;"#;
    let git = repo.fake_git(&answering(&repo, many));
    let all = Totals {
        files: 40_000,
        added: 0,
        removed: 0,
        is_short: false,
    };
    assert_eq!(git.changes(repo.root()), Ok(Some(all)));
}

// What git says on its other output never holds it up, however much.
#[test]
fn a_git_that_says_far_too_much_of_its_errors_still_answers() {
    let repo = Repo::new();
    let loud = r#"  *" status "*) i=0; while [ $i -lt 20000 ]; do echo 'warning: something' >&2; i=$((i+1)); done; printf '? new\000' ;;"#;
    let git = repo.fake_git(&answering(&repo, loud));
    let one = Totals {
        files: 1,
        ..Totals::default()
    };
    assert_eq!(git.changes(repo.root()), Ok(Some(one)));
}

#[test]
fn a_root_or_a_list_of_filters_that_was_cut_is_not_read() {
    let repo = Repo::new();
    let tiny = Patience { output: 4, ..ROOM };
    let git = repo.flux_git().with_patience(tiny);
    assert_eq!(git.changes(repo.root()), Err(Unasked::NoRoot));
    let filters = format!(
        r#"case " $* " in
  *" rev-parse "*) echo '{}' ;;
  *" config "*) while :; do printf 'local\000filter.one-more.clean\000'; done ;;
  *) ;;
esac"#,
        repo.root().display()
    );
    let room_for_the_root = Patience {
        output: 4096,
        ..ROOM
    };
    let endless = repo.fake_git(&filters).with_patience(room_for_the_root);
    assert_eq!(endless.changes(repo.root()), Err(Unasked::TooManyFilters));
}
