//! What a tab's row says: its status dot, its name and the line under it.

use crate::mux::{Activity, Attention};
use flux_renderer::TabStatus;

/// The sidebar dot for a tab, from what each of its panes is doing.
///
/// A failure or a bell outranks "running": a program that rings for
/// you is almost always still running, and a tab with a dev server in
/// one pane and a failed test run in the other must not just stay
/// green. A plain "finished" does not — if something is running, that
/// is the more useful thing to know.
///
/// Running splits in two: filled while any pane is working, hollow
/// when every running pane has gone quiet waiting for keys.
///
/// Each thing the tab has says a dot, and the strongest of them, by
/// [`strength`], is the tab's: that order is kept there alone.
fn tab_status(activities: &[Activity], attention: Option<Attention>) -> TabStatus {
    let has = |activity| activities.contains(&activity);
    let said = [
        has(Activity::Blocked).then_some(TabStatus::NeedsYou),
        has(Activity::Working).then_some(TabStatus::Running),
        has(Activity::Waiting).then_some(TabStatus::Waiting),
        attention.map(|attention| match attention {
            Attention::Failed => TabStatus::Failed,
            Attention::Bell => TabStatus::Bell,
            Attention::Finished => TabStatus::Finished,
        }),
    ];
    strongest(said.into_iter().flatten())
}

/// A tab's dot at `now`, from memory alone: no folder or branch is
/// read.
pub(super) fn status_of(tab: &crate::mux::Tab, now: std::time::Instant) -> TabStatus {
    let activities: Vec<Activity> = tab.root.panes().iter().map(|p| p.activity(now)).collect();
    tab_status(&activities, tab.attention)
}

/// The strongest of `statuses`, by [`strength`]: what a tab shows of
/// all it has, and a closed group of all its tabs. `Idle` for none.
pub(super) fn strongest(statuses: impl Iterator<Item = TabStatus>) -> TabStatus {
    statuses.fold(TabStatus::Idle, |strong, status| {
        if strength(status) > strength(strong) {
            status
        } else {
            strong
        }
    })
}

/// How strongly a dot asks to be seen, the one order of the dots. A
/// program that has stopped to ask comes before everything: it will
/// not move until you answer. Then a failure, a bell, a command
/// running, one waiting for keys, one finished.
const fn strength(status: TabStatus) -> u8 {
    match status {
        TabStatus::Idle => 0,
        TabStatus::Finished => 1,
        TabStatus::Waiting => 2,
        TabStatus::Running => 3,
        TabStatus::Bell => 4,
        TabStatus::Failed => 5,
        TabStatus::NeedsYou => 6,
    }
}

/// What the sidebar says of one tab, asked of the disk and the
/// system once per draw.
pub(super) struct TabFacts {
    /// The folder of the shell in front (see `Tab::shell_in_front`),
    /// and the git branch there.
    pub(super) cwd: Option<std::path::PathBuf>,
    pub(super) branch: Option<String>,
    /// What runs in front in that shell, when not the shell itself.
    pub(super) program: Option<String>,
    pub(super) status: TabStatus,
}

impl TabFacts {
    pub(super) fn of(tab: &crate::mux::Tab, now: std::time::Instant) -> Self {
        let cwd = tab
            .shell_in_front()
            .and_then(|p| p.terminal.cwd().map(std::path::Path::to_path_buf));
        let branch = cwd.as_deref().and_then(git_branch);
        let program = tab
            .shell_in_front()
            .filter(|p| p.terminal.is_executing())
            .and_then(crate::mux::Pane::foreground_process_name);
        Self {
            cwd,
            branch,
            program,
            status: status_of(tab, now),
        }
    }
}

/// The dim second line: the foreground program, then the branch.
fn tab_subtitle(program: Option<&str>, branch: Option<&str>) -> String {
    match (program, branch) {
        (Some(program), Some(branch)) => format!("{program} · {branch}"),
        (Some(only), None) | (None, Some(only)) => only.to_string(),
        (None, None) => String::new(),
    }
}

thread_local! {
    /// The git files that could not be read, each said once: the
    /// sidebar asks again at every draw.
    static UNREADABLE: std::cell::RefCell<std::collections::HashSet<std::path::PathBuf>> =
        std::cell::RefCell::new(std::collections::HashSet::new());
}

/// What is in `file`, one of git's own. `None` if it is not there,
/// which is the usual thing (most folders are not a repository's
/// top). `None` too if it is there and cannot be read, and that is
/// logged, once for each file: a folder that is a repository must
/// not pass for one that is not without a word.
fn git_file(file: &std::path::Path) -> Option<String> {
    match std::fs::read_to_string(file) {
        Ok(content) => Some(content),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            if UNREADABLE.with_borrow_mut(|said| said.insert(file.to_path_buf())) {
                log::warn!("{}: {e}; no branch is shown for it", file.display());
            }
            None
        }
    }
}

/// Current git branch for `cwd` (walking up; worktree `.git` files
/// followed). None outside a repository. The sidebar's, and a block's
/// menu reads its folder's by it.
pub(in crate::app) fn git_branch(cwd: &std::path::Path) -> Option<String> {
    let mut dir = Some(cwd);
    while let Some(d) = dir {
        let dot_git = d.join(".git");
        let head_path = if dot_git.is_file() {
            // Worktree: `.git` is a file "gitdir: <path>".
            let content = git_file(&dot_git)?;
            let gitdir = content.trim().strip_prefix("gitdir: ")?.to_string();
            let base = std::path::Path::new(&gitdir);
            let abs = if base.is_absolute() {
                base.to_path_buf()
            } else {
                d.join(base)
            };
            abs.join("HEAD")
        } else {
            dot_git.join("HEAD")
        };
        if let Some(content) = git_file(&head_path) {
            let content = content.trim();
            return Some(match content.strip_prefix("ref: refs/heads/") {
                Some(branch) => branch.to_string(),
                None => content.chars().take(7).collect(), // detached
            });
        }
        dir = d.parent();
    }
    None
}

/// Label for a tab: just the current folder's name — it's always the
/// user on their own machine, so `user@host` titles are noise
/// (dogfood 08-23). Home shows as `~`; the shell-set OSC title is
/// only a fallback when no cwd is known yet.
pub(in crate::app) fn tab_label(tab: &crate::mux::Tab) -> String {
    let name = tab_name(tab);
    if tab.is_zoomed() {
        format!("{name} (zoomed)")
    } else {
        name
    }
}

/// What a tab is called, in its row, the window title, a close's
/// question and the quit list: the name the person gave it; else the
/// title its program gave; else its folder. A page has its own.
pub(in crate::app) fn tab_name(tab: &crate::mux::Tab) -> String {
    match tab.page() {
        Some(crate::mux::Page::Settings) => return "Settings".to_string(),
        None => {}
    }
    if let Some(name) = tab.name() {
        return name.to_string();
    }
    match session_title(tab) {
        Some(title) => title,
        None => folder_name(tab),
    }
}

/// The dim second line of a tab's row. It begins with what the first
/// line would have said had it not taken it: with a name there, the
/// program's title, else the folder; with the program's title there,
/// the folder; with the folder there, the program in front. Then the
/// branch.
pub(super) fn tab_second_line(tab: &crate::mux::Tab, facts: &TabFacts) -> String {
    let branch = facts.branch.as_deref();
    match (tab.name(), session_title(tab)) {
        (Some(_), Some(title)) => tab_subtitle(Some(&title), branch),
        (Some(_), None) | (None, Some(_)) => tab_subtitle(Some(&folder_name(tab)), branch),
        (None, None) => tab_subtitle(facts.program.as_deref(), branch),
    }
}

/// The title the running program gave its pane: Claude Code's
/// session name, an editor's file. `None` at the prompt, and for a
/// title from before this command began — that one is the shell's own
/// (`user@host:~`, which says nothing the folder does not) or one an
/// earlier program left behind.
pub(super) fn session_title(tab: &crate::mux::Tab) -> Option<String> {
    let pane = tab.shell_in_front()?;
    if !pane.terminal.is_executing() {
        return None;
    }
    // The label the program reports for itself comes first; then the
    // window title it set.
    let reported = pane
        .terminal
        .program_status()
        .and_then(|said| said.title)
        .map(|title| title.trim().to_string())
        .filter(|title| !title.is_empty());
    reported.or_else(|| {
        let (title, since) = pane.command_title.as_ref()?;
        let running = pane.terminal.last_command()?;
        (*since == running.started)
            .then(|| title.trim().to_string())
            .filter(|title| !title.is_empty())
    })
}

/// The name of the folder the tab is in; `~` for home.
fn folder_name(tab: &crate::mux::Tab) -> String {
    if let Some(cwd) = tab.shell_in_front().and_then(|p| p.terminal.cwd()) {
        if dirs::home_dir().is_some_and(|home| home == cwd) {
            return "~".to_string();
        }
        if let Some(name) = cwd.file_name() {
            return name.to_string_lossy().into_owned();
        }
        return "/".to_string();
    }
    match tab.title() {
        Some(title) if !title.is_empty() => title.to_string(),
        _ => "shell".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Activity::{AtPrompt, Waiting, Working};

    #[test]
    fn failure_and_bell_show_through_a_running_command() {
        for activities in [&[Working][..], &[Waiting], &[AtPrompt], &[]] {
            assert_eq!(
                tab_status(activities, Some(Attention::Failed)),
                TabStatus::Failed
            );
            assert_eq!(
                tab_status(activities, Some(Attention::Bell)),
                TabStatus::Bell
            );
        }
    }

    #[test]
    fn running_outranks_a_plain_finish_and_idle_is_idle() {
        assert_eq!(
            tab_status(&[Working], Some(Attention::Finished)),
            TabStatus::Running
        );
        assert_eq!(tab_status(&[Working], None), TabStatus::Running);
        assert_eq!(
            tab_status(&[AtPrompt], Some(Attention::Finished)),
            TabStatus::Finished
        );
        assert_eq!(tab_status(&[AtPrompt], None), TabStatus::Idle);
        assert_eq!(tab_status(&[], None), TabStatus::Idle);
    }

    /// Hollow only when everything that runs is waiting: one pane
    /// still working keeps the dot filled.
    #[test]
    fn a_tab_waits_only_when_every_running_pane_waits() {
        assert_eq!(tab_status(&[Waiting], None), TabStatus::Waiting);
        assert_eq!(tab_status(&[Waiting, AtPrompt], None), TabStatus::Waiting);
        assert_eq!(tab_status(&[Waiting, Working], None), TabStatus::Running);
        assert_eq!(
            tab_status(&[Waiting], Some(Attention::Finished)),
            TabStatus::Waiting
        );
    }

    #[test]
    fn subtitle_names_the_program_then_the_branch() {
        assert_eq!(tab_subtitle(Some("claude"), Some("main")), "claude · main");
        assert_eq!(tab_subtitle(Some("vim"), None), "vim");
        assert_eq!(tab_subtitle(None, Some("main")), "main");
        assert_eq!(tab_subtitle(None, None), "");
    }

    /// A folder for one test's repository, removed when dropped.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("flux-git-{name}-{}", std::process::id()));
            drop(std::fs::remove_dir_all(&dir));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            drop(std::fs::remove_dir_all(&self.0));
        }
    }

    #[test]
    fn the_branch_is_read_from_a_repository_and_from_a_worktree() {
        use flux_testlog::logged;
        let folder = Folder::new("branch");
        let repo = folder.0.join("repo");
        std::fs::create_dir_all(repo.join(".git/worktrees/side")).unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(
            repo.join(".git/worktrees/side/HEAD"),
            "ref: refs/heads/side\n",
        )
        .unwrap();
        let tree = folder.0.join("tree");
        std::fs::create_dir_all(&tree).unwrap();
        let gitdir = repo.join(".git/worktrees/side");
        std::fs::write(tree.join(".git"), format!("gitdir: {}\n", gitdir.display())).unwrap();

        // Folders on the way up that are no repository's top are the
        // usual thing: nothing is logged for them.
        let (branches, log) = logged(|| (git_branch(&repo.join("src")), git_branch(&tree)));
        assert_eq!(branches.0.as_deref(), Some("main"));
        assert_eq!(branches.1.as_deref(), Some("side"));
        assert!(log.is_empty(), "{log:?}");
    }

    /// A worktree's `.git` that is there and cannot be read is not
    /// "no repository" in silence: the log says why no branch shows,
    /// once.
    #[cfg(unix)]
    #[test]
    fn a_git_file_that_cannot_be_read_is_logged_once() {
        use flux_testlog::{at, logged};
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("unreadable");
        let dot_git = folder.0.join(".git");
        std::fs::write(&dot_git, "gitdir: elsewhere\n").unwrap();
        std::fs::set_permissions(&dot_git, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read_to_string(&dot_git).is_ok() {
            eprintln!("SKIPPED: this user reads files whatever their mode");
            return;
        }

        let (branch, log) = logged(|| git_branch(&folder.0));
        assert_eq!(branch, None);
        let warned = at(&log, log::Level::Warn);
        assert_eq!(warned.len(), 1, "{log:?}");
        assert!(
            warned[0].starts_with(&format!("{}: ", dot_git.display()))
                && warned[0].ends_with("; no branch is shown for it"),
            "{warned:?}"
        );
        let (again, log) = logged(|| git_branch(&folder.0));
        assert_eq!(again, None);
        assert!(log.is_empty(), "said once: {log:?}");
    }
}
