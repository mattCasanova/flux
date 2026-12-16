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
fn tab_status(activities: &[Activity], attention: Option<Attention>) -> TabStatus {
    // A program that has stopped to ask comes before everything: it
    // will not move until you answer.
    if activities.contains(&Activity::Blocked) {
        return TabStatus::NeedsYou;
    }
    let working = activities.contains(&Activity::Working);
    let waiting = activities.contains(&Activity::Waiting);
    match (attention, working, waiting) {
        (Some(Attention::Failed), _, _) => TabStatus::Failed,
        (Some(Attention::Bell), _, _) => TabStatus::Bell,
        (_, true, _) => TabStatus::Running,
        (_, false, true) => TabStatus::Waiting,
        (Some(Attention::Finished), false, false) => TabStatus::Finished,
        (None, false, false) => TabStatus::Idle,
    }
}

/// What the sidebar says of one tab, asked of the disk and the
/// system once per draw.
pub(super) struct TabFacts {
    /// The focused pane's folder, and the git branch there.
    pub(super) cwd: Option<std::path::PathBuf>,
    pub(super) branch: Option<String>,
    /// What is in front in the focused pane, when not the shell.
    pub(super) program: Option<String>,
    pub(super) status: TabStatus,
}

impl TabFacts {
    pub(super) fn of(tab: &crate::mux::Tab, now: std::time::Instant) -> Self {
        let cwd = tab
            .focused_pane()
            .and_then(|p| p.terminal.cwd().map(std::path::Path::to_path_buf));
        let branch = cwd.as_deref().and_then(git_branch);
        let activities: Vec<Activity> = tab.root.panes().iter().map(|p| p.activity(now)).collect();
        let program = tab
            .focused_pane()
            .filter(|p| p.terminal.is_executing())
            .and_then(|p| p.pty.foreground_process_name());
        Self {
            cwd,
            branch,
            program,
            status: tab_status(&activities, tab.attention),
        }
    }
}

/// The dim second line: the foreground program, then the branch.
pub(super) fn tab_subtitle(program: Option<&str>, branch: Option<&str>) -> String {
    match (program, branch) {
        (Some(program), Some(branch)) => format!("{program} · {branch}"),
        (Some(only), None) | (None, Some(only)) => only.to_string(),
        (None, None) => String::new(),
    }
}

/// Current git branch for `cwd` (walking up; worktree `.git` files
/// followed). None outside a repository.
fn git_branch(cwd: &std::path::Path) -> Option<String> {
    let mut dir = Some(cwd);
    while let Some(d) = dir {
        let dot_git = d.join(".git");
        let head_path = if dot_git.is_file() {
            // Worktree: `.git` is a file "gitdir: <path>".
            let content = std::fs::read_to_string(&dot_git).ok()?;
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
        if let Ok(content) = std::fs::read_to_string(&head_path) {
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

pub(in crate::app) fn tab_name(tab: &crate::mux::Tab) -> String {
    match tab.page() {
        Some(crate::mux::Page::Settings) => return "Settings".to_string(),
        None => {}
    }
    match session_title(tab) {
        Some(title) => title,
        None => folder_name(tab),
    }
}

/// The title the running program gave its pane: Claude Code's
/// session name, an editor's file. `None` at the prompt, and for a
/// title from before this command began — that one is the shell's own
/// (`user@host:~`, which says nothing the folder does not) or one an
/// earlier program left behind.
pub(super) fn session_title(tab: &crate::mux::Tab) -> Option<String> {
    let pane = tab.focused_pane()?;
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
pub(super) fn folder_name(tab: &crate::mux::Tab) -> String {
    if let Some(cwd) = tab.focused_pane().and_then(|p| p.terminal.cwd()) {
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

/// A path fit for one line of a notice: control characters dropped,
/// and a long one cut in the middle, keeping both ends.
pub(in crate::app) fn short_path(path: &std::path::Path) -> String {
    const KEEP: usize = 24;
    let clean: Vec<char> = path
        .display()
        .to_string()
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    if clean.len() <= KEEP * 2 + 1 {
        return clean.into_iter().collect();
    }
    let head: String = clean.iter().take(KEEP).collect();
    let tail: String = clean.iter().skip(clean.len() - KEEP).collect();
    format!("{head}…{tail}")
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
}
