//! The hub, against fake gits that run the real one on the test's own
//! repository, some held still on a `go` file in the scratch folder.
//! The child waits; the test does not sleep.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use flux_work::{Pool, Wake};
use log::Level;

use super::repo::{ROOM, Repo};
use crate::{AskError, Git, Hub, News, Root, RootIs, Side};

/// Where a git that was not stopped would still hold its worker: it
/// sleeps for thirty seconds.
const KILLED: Duration = Duration::from_secs(10);

/// A hub with its pool of two, and the pool's wakes. Dropped in that
/// order: the hub, the pool, then what the pool wakes.
struct Setup {
    hub: Hub,
    pool: Arc<Pool>,
    wakes: Receiver<()>,
}

impl Setup {
    fn new(git: Git) -> Self {
        let (signal, wakes) = mpsc::channel();
        let wake: Wake = Arc::new(move || signal.send(()).unwrap());
        let pool = Arc::new(Pool::new(NonZeroUsize::new(2).unwrap(), wake).unwrap());
        Self {
            hub: Hub::new(git, Arc::clone(&pool)),
            pool,
            wakes,
        }
    }

    /// Wait until no job is left, and take what came.
    fn settle(&mut self) -> Vec<News> {
        assert!(self.pool.wait_idle(ROOM));
        self.hub.take()
    }
}

/// A fake git that runs `first` in the shell, then the real git.
fn then_git(repo: &Repo, first: &str) -> Git {
    repo.fake_git(&format!("{first}\nexec git \"$@\""), ROOM)
}

/// A file in the scratch folder, as the fake's shell names it.
fn scratch(repo: &Repo, name: &str) -> PathBuf {
    repo.dir().join(name)
}

/// Wait until `path` exists: a fake made it.
fn until_made(path: &Path) {
    let began = Instant::now();
    while !path.exists() {
        assert!(began.elapsed() < ROOM, "{} was never made", path.display());
        std::thread::yield_now();
    }
}

fn make(path: &Path) {
    std::fs::write(path, "").unwrap();
}

fn folders_read(news: &[News]) -> Vec<&Path> {
    news.iter()
        .map(|news| match news {
            News::FolderRead(folder) => folder.as_path(),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn changes_read(news: &[News]) -> Vec<&Root> {
    news.iter()
        .map(|news| match news {
            News::ChangesAre(root) => root,
            other => panic!("{other:?}"),
        })
        .collect()
}

/// A repository with one file changed in the tree, and its root.
fn one_changed(name: &str) -> (Repo, Root) {
    let repo = Repo::new(name);
    repo.write("a.txt", "a\n");
    repo.commit_all("a");
    repo.write("a.txt", "b\n");
    let root = repo.git_root();
    (repo, root)
}

#[test]
fn a_folder_is_asked_once_and_its_root_kept() {
    let repo = Repo::new("hub-root");
    let (mut setup, calls) = counting(&repo);
    assert!(matches!(setup.hub.root_of(repo.root()), RootIs::Asking));
    assert!(matches!(setup.hub.root_of(repo.root()), RootIs::Asking));
    assert_eq!(folders_read(&setup.settle()), [repo.root()]);
    let RootIs::Is(root) = setup.hub.root_of(repo.root()) else {
        panic!("no root")
    };
    assert_eq!(root.path(), repo.root());
    assert_eq!(asked(&calls, "rev-parse"), 1);
}

/// A hub whose git writes the words of each call to the file it
/// returns, then runs the real git.
fn counting(repo: &Repo) -> (Setup, PathBuf) {
    let calls = scratch(repo, "calls");
    let git = then_git(repo, &format!("echo \"$*\" >> '{}'", calls.display()));
    (Setup::new(git), calls)
}

/// How many calls written to `calls` hold `words`.
fn asked(calls: &Path, words: &str) -> usize {
    let text = std::fs::read_to_string(calls).unwrap();
    text.lines().filter(|line| line.contains(words)).count()
}

#[test]
fn a_folder_in_no_repository_is_not_one() {
    let repo = Repo::new("hub-none");
    let plain = scratch(&repo, "plain");
    std::fs::create_dir_all(&plain).unwrap();
    let mut setup = Setup::new(repo.flux_git());
    setup.hub.root_of(&plain);
    assert_eq!(folders_read(&setup.settle()), [plain.as_path()]);
    let RootIs::Not(error) = setup.hub.root_of(&plain) else {
        panic!("a root")
    };
    assert_eq!(*error, AskError::NotARepository(plain.clone()));
}

#[test]
fn git_missing_is_no_git() {
    let repo = Repo::new("hub-no-git");
    let missing = PathBuf::from("/nonexistent/flux-test/git");
    let mut setup = Setup::new(Git::with_program(missing.clone(), ROOM));
    setup.hub.root_of(repo.root());
    setup.settle();
    let RootIs::Not(error) = setup.hub.root_of(repo.root()) else {
        panic!("a root")
    };
    assert_eq!(*error, AskError::NoGit(missing));
}

/// `root_known` asks git nothing: a folder never asked is unknown
/// and stays so; once asked, it says what `root_of` says.
#[test]
fn root_known_asks_nothing() {
    let repo = Repo::new("hub-known");
    let (mut setup, calls) = counting(&repo);
    assert!(setup.hub.root_known(repo.root()).is_none());
    assert!(setup.pool.wait_idle(ROOM));
    assert!(!calls.exists(), "git was asked");
    setup.hub.root_of(repo.root());
    let known = setup.hub.root_known(repo.root());
    assert!(matches!(known, Some(RootIs::Asking)), "{known:?}");
    setup.settle();
    let Some(RootIs::Is(root)) = setup.hub.root_known(repo.root()) else {
        panic!("no root known")
    };
    assert_eq!(root.path(), repo.root());
    assert_eq!(asked(&calls, "rev-parse"), 1);
}

/// Asked again, a folder that was in no repository is asked of git
/// once more, and found in the repository made there since. A
/// question in flight, or a root known, is not asked again.
#[test]
fn asking_a_folder_again_drops_its_error_only() {
    let repo = Repo::new("hub-ask-again");
    let plain = scratch(&repo, "plain");
    std::fs::create_dir_all(&plain).unwrap();
    let (calls, go) = (scratch(&repo, "calls"), scratch(&repo, "go"));
    let hold = format!(
        "echo \"$*\" >> '{}'; until [ -e '{}' ]; do sleep 0.01; done",
        calls.display(),
        go.display()
    );
    let mut setup = Setup::new(then_git(&repo, &hold));
    setup.hub.root_of(&plain);
    until_made(&calls);
    setup.hub.ask_folder_again(&plain);
    make(&go);
    assert_eq!(folders_read(&setup.settle()), [plain.as_path()]);
    assert!(matches!(
        setup.hub.root_known(&plain),
        Some(RootIs::Not(AskError::NotARepository(_)))
    ));

    repo.plain_git_in(&plain, &["init", "-q", "-b", "main"]);
    setup.hub.ask_folder_again(&plain);
    assert!(matches!(setup.hub.root_known(&plain), Some(RootIs::Asking)));
    assert_eq!(folders_read(&setup.settle()), [plain.as_path()]);
    let Some(RootIs::Is(root)) = setup.hub.root_known(&plain) else {
        panic!("no root known")
    };
    assert_eq!(root.path(), plain.canonicalize().unwrap());

    setup.hub.ask_folder_again(&plain);
    assert!(matches!(setup.hub.root_known(&plain), Some(RootIs::Is(_))));
    assert_eq!(setup.settle().len(), 0);
    assert_eq!(asked(&calls, "rev-parse"), 2);
}

/// The first status is held on `go` while two more refreshes come:
/// they make one more run, not two.
#[test]
fn two_refreshes_while_one_runs_make_one_more_run_not_two() {
    let repo = Repo::new("hub-again");
    let (calls, go) = (scratch(&repo, "calls"), scratch(&repo, "go"));
    let hold = format!(
        "case \"$*\" in *' status '*) echo status >> '{}'; until [ -e '{}' ]; do sleep 0.01; done;; esac",
        calls.display(),
        go.display()
    );
    let root = repo.git_root();
    let mut setup = Setup::new(then_git(&repo, &hold));
    setup.hub.refresh(&root);
    until_made(&calls);
    setup.hub.refresh(&root);
    setup.hub.refresh(&root);
    make(&go);
    assert_eq!(changes_read(&setup.settle()), [&root]);
    assert_eq!(changes_read(&setup.settle()), [&root]);
    assert_eq!(setup.settle().len(), 0);
    let text = std::fs::read_to_string(calls).unwrap();
    assert_eq!(text.lines().count(), 2, "{text}");
}

/// Root A's git is held on `go`; root B's answer comes first.
#[test]
fn two_roots_do_not_wait_on_each_other() {
    let repo = Repo::new("hub-two");
    let other = scratch(&repo, "b");
    repo.plain_git_in(repo.dir(), &["init", "-q", "-b", "main", "b"]);
    let go = scratch(&repo, "go");
    let hold = format!(
        "case \"$2\" in */repo) until [ -e '{}' ]; do sleep 0.01; done;; esac",
        go.display()
    );
    let a = repo.git_root();
    let b = repo.flux_git().root(&other).unwrap();
    let mut setup = Setup::new(then_git(&repo, &hold));
    setup.hub.refresh(&a);
    setup.hub.refresh(&b);
    setup.wakes.recv_timeout(ROOM).unwrap();
    assert_eq!(changes_read(&setup.hub.take()), [&b]);
    assert_eq!(setup.hub.changes(&a), None);
    make(&go);
    assert_eq!(changes_read(&setup.settle()), [&a]);
    assert!(matches!(setup.hub.changes(&a), Some(Ok(_))));
}

/// A diff whose `who` forgot it: its git is killed, not left to
/// sleep, and its answer never given.
#[test]
fn a_diff_for_a_forgotten_who_is_not_delivered_and_its_git_dies() {
    let (repo, root) = one_changed("hub-forget");
    let entry = repo.flux_git().changes(&root).unwrap().files[0]
        .entry
        .clone();
    let started = scratch(&repo, "started");
    let hang = format!(
        "case \"$*\" in *diff-files*) touch '{}'; exec sleep 30;; esac",
        started.display()
    );
    let mut setup = Setup::new(then_git(&repo, &hang));
    setup.hub.want_diff(7, &root, &entry, Side::Tree);
    until_made(&started);
    setup.hub.forget(7);
    assert!(setup.pool.wait_idle(KILLED));
    assert_eq!(setup.hub.take().len(), 0);
}

#[test]
fn an_answer_for_an_older_ticket_is_dropped() {
    let (repo, root) = one_changed("hub-ticket");
    let entry = repo.flux_git().changes(&root).unwrap().files[0]
        .entry
        .clone();
    let mut setup = Setup::new(repo.flux_git());
    let older = setup.hub.want_diff(7, &root, &entry, Side::Tree);
    let newer = setup.hub.want_diff(7, &root, &entry, Side::Tree);
    assert_ne!(older, newer);
    let news = setup.settle();
    let [
        News::DiffIs {
            who,
            ticket,
            result,
        },
    ] = news.as_slice()
    else {
        panic!("{news:?}")
    };
    assert_eq!((*who, *ticket), (7, newer));
    assert_eq!(result.as_ref().unwrap().added, 1);
}

/// git fails status the first time it is asked, and answers the next.
#[test]
fn a_failed_run_gives_its_error_and_the_next_refresh_asks_again() {
    let repo = Repo::new("hub-fails");
    let failed = scratch(&repo, "failed");
    let once = format!(
        "case \"$*\" in *' status '*) if [ ! -e '{0}' ]; then touch '{0}'; echo 'fatal: test' >&2; exit 128; fi;; esac",
        failed.display()
    );
    let root = repo.git_root();
    let mut setup = Setup::new(then_git(&repo, &once));
    setup.hub.refresh(&root);
    assert_eq!(changes_read(&setup.settle()), [&root]);
    let failure = AskError::Failed {
        what: "git status",
        code: Some(128),
        stderr: "fatal: test".to_owned(),
    };
    assert_eq!(setup.hub.changes(&root), Some(&Err(failure)));
    setup.hub.refresh(&root);
    assert_eq!(changes_read(&setup.settle()), [&root]);
    assert!(matches!(setup.hub.changes(&root), Some(Ok(_))));
}

#[test]
fn a_root_deleted_while_asked_gives_an_error_not_a_stale_list() {
    let (repo, root) = one_changed("hub-deleted");
    let mut setup = Setup::new(repo.flux_git());
    setup.hub.refresh(&root);
    setup.settle();
    assert!(matches!(setup.hub.changes(&root), Some(Ok(_))));
    std::fs::remove_dir_all(repo.root()).unwrap();
    setup.hub.refresh(&root);
    setup.settle();
    let Some(Err(AskError::Failed { what, code, .. })) = setup.hub.changes(&root) else {
        panic!("{:?}", setup.hub.changes(&root))
    };
    assert_eq!((*what, *code), ("git config", Some(128)));
}

#[test]
fn dropping_the_hub_stops_its_running_git() {
    let repo = Repo::new("hub-drop");
    let started = scratch(&repo, "started");
    let hang = format!(
        "case \"$*\" in *' status '*) touch '{}'; exec sleep 30;; esac",
        started.display()
    );
    let root = repo.git_root();
    let setup = Setup::new(then_git(&repo, &hang));
    let mut hub = setup.hub;
    hub.refresh(&root);
    until_made(&started);
    drop(hub);
    assert!(setup.pool.wait_idle(KILLED));
}

/// An error that repeats is warned of once; one that only says what
/// is (a folder in no repository) is not warned of at all.
#[test]
fn a_repeating_error_is_warned_of_once() {
    let repo = Repo::new("hub-warn");
    let fails = "case \"$*\" in *' status '*) echo 'fatal: test' >&2; exit 128;; esac";
    let root = repo.git_root();
    let plain = scratch(&repo, "plain");
    std::fs::create_dir_all(&plain).unwrap();
    let mut setup = Setup::new(then_git(&repo, fails));
    let ((), first) = flux_testlog::logged(|| {
        setup.hub.root_of(&plain);
        setup.hub.refresh(&root);
        setup.settle();
    });
    let ((), again) = flux_testlog::logged(|| {
        setup.hub.refresh(&root);
        setup.settle();
    });
    let line = format!(
        "git, for {}: git status failed (exit code 128): fatal: test",
        root.path().display()
    );
    assert_eq!(flux_testlog::at(&first, Level::Warn), [line.as_str()]);
    assert_eq!(flux_testlog::at(&again, Level::Warn), [""; 0]);
}

#[test]
fn each_answer_wakes_once() {
    let (repo, root) = one_changed("hub-wakes");
    let entry = repo.flux_git().changes(&root).unwrap().files[0]
        .entry
        .clone();
    let mut setup = Setup::new(repo.flux_git());
    setup.hub.root_of(repo.root());
    setup.hub.refresh(&root);
    setup.hub.want_diff(1, &root, &entry, Side::Staged);
    let news = setup.settle();
    assert_eq!((news.len(), setup.wakes.try_iter().count()), (3, 3));
}

/// A status run reads the repository's local branches too, and the
/// hub keeps them beside the changes: each named in full, slashes and
/// all, the one checked out marked, with its last commit's subject.
#[test]
fn a_status_run_reads_the_branches_too() {
    let (repo, root) = one_changed("hub-branches");
    repo.git(&["branch", "feat/x"]);
    let mut setup = Setup::new(repo.flux_git());
    assert!(setup.hub.branches(&root).is_none());
    setup.hub.refresh(&root);
    assert_eq!(changes_read(&setup.settle()), [&root]);
    let read = setup.hub.branches(&root).unwrap().as_ref().unwrap();
    let mut listed: Vec<(&str, bool, &str)> = read
        .iter()
        .map(|branch| {
            (
                branch.name.as_str(),
                branch.current,
                branch.subject.as_str(),
            )
        })
        .collect();
    listed.sort_unstable();
    assert_eq!(listed, [("feat/x", false, "a"), ("main", true, "a")]);
}
