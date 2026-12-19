//! The hover card of a tab: the lines that say what it is doing.

use flux_renderer::TabStatus;

use super::facts::{TabFacts, session_title};

/// `folder` as a person writes it: `~` for the home folder. The
/// footer strip writes it so too.
pub(in crate::app) fn folder_in_full(folder: &std::path::Path) -> String {
    match dirs::home_dir() {
        Some(home) if folder == home => "~".to_string(),
        Some(home) => match folder.strip_prefix(&home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => folder.display().to_string(),
        },
        None => folder.display().to_string(),
    }
}

/// One line of a tab's card.
fn card_line(
    icon: flux_renderer::Icon,
    text: String,
    tone: flux_renderer::CardTone,
) -> flux_renderer::CardLine {
    flux_renderer::CardLine {
        icon: Some(icon),
        text,
        tone,
        keep_end: icon == flux_renderer::Icon::Folder,
    }
}

/// The card for a tab: its state, then what Flux knows of its
/// focused pane (`facts`), a line for each thing it does know.
pub(super) fn tab_card(
    tab: &crate::mux::Tab,
    facts: &TabFacts,
    now: std::time::Instant,
) -> flux_renderer::SidebarCard {
    use flux_renderer::{CardTone, Icon};
    // What the tab's programs say of themselves: the most pressing.
    let said = tab
        .root
        .panes()
        .iter()
        .filter(|pane| pane.terminal.is_executing())
        .filter_map(|pane| pane.terminal.program_status())
        .max_by_key(|said| said.state);
    let state = card_state(facts.status, said.as_ref());
    let mut lines = Vec::new();
    if let Some(title) = session_title(tab) {
        lines.push(card_line(Icon::SquareTerminal, title, CardTone::Strong));
    }
    if let Some(said) = &said {
        lines.extend(program_lines(said));
    }
    if let Some(cwd) = &facts.cwd {
        lines.push(card_line(
            Icon::Folder,
            folder_in_full(cwd),
            CardTone::Plain,
        ));
    }
    if let Some(branch) = &facts.branch {
        lines.push(card_line(Icon::GitBranch, branch.clone(), CardTone::Plain));
    }
    lines.extend(last_command_line(tab, now));
    // What is in front: by the process's name, or the name the
    // program gave for itself.
    let in_front = facts
        .program
        .clone()
        .or_else(|| said.as_ref().and_then(|said| said.app.clone()))
        .unwrap_or_else(|| "Shell".to_string());
    lines.push(card_line(Icon::Terminal, in_front, CardTone::Dim));
    flux_renderer::SidebarCard { state, lines }
}

/// The card's first line: the tab's state in words. None for a tab
/// at rest.
fn card_state(
    status: TabStatus,
    said: Option<&flux_terminal::status::Summary>,
) -> Option<(TabStatus, String)> {
    use flux_terminal::status::Kind;
    let words = match status {
        TabStatus::Idle => None,
        TabStatus::Running => Some("Working"),
        TabStatus::Waiting => Some("Waiting for you"),
        TabStatus::Finished => Some("Finished"),
        TabStatus::Failed => Some("Failed"),
        TabStatus::Bell => Some("Rang the bell"),
        TabStatus::NeedsYou => Some(match said.and_then(|said| said.kind) {
            Some(Kind::Permission) => "Needs you: permission",
            Some(Kind::Question) => "Needs you: a question",
            Some(Kind::Auth) => "Needs you: sign-in",
            None => "Needs you",
        }),
    };
    words.map(|words| (status, words.to_string()))
}

/// The lines a program gives of itself: what it is doing or asking,
/// and how many helpers it has at work.
fn program_lines(said: &flux_terminal::status::Summary) -> Vec<flux_renderer::CardLine> {
    use flux_renderer::{CardTone, Icon};
    use flux_terminal::status::State;
    let mut lines = Vec::new();
    if let Some(msg) = said
        .msg
        .as_ref()
        .filter(|_| matches!(said.state, State::Working | State::Blocked))
    {
        // In quotes: these are the program's words, not Flux's.
        lines.push(card_line(Icon::Info, format!("“{msg}”"), CardTone::Plain));
    }
    if said.under > 0 {
        lines.push(card_line(
            Icon::Rows2,
            format!("{} of {} helpers at work", said.busy_under, said.under),
            CardTone::Plain,
        ));
    }
    lines
}

/// The line for the last command of the shell in front, and how it went.
/// None when no command has run, or its text is not known.
fn last_command_line(
    tab: &crate::mux::Tab,
    now: std::time::Instant,
) -> Option<flux_renderer::CardLine> {
    let last = tab
        .shell_in_front()
        .and_then(|p| p.terminal.last_command())?;
    // Whole seconds while it runs: the card is not a stopwatch,
    // and is redrawn only when something else changes.
    let how_it_went = match last.finished {
        None => format!(
            "running {}s",
            now.saturating_duration_since(last.started).as_secs()
        ),
        Some((Some(0) | None, took)) => flux_terminal::state::human_duration(took),
        Some((Some(code), took)) => format!(
            "failed ({code}) · {}",
            flux_terminal::state::human_duration(took)
        ),
    };
    (!last.text.is_empty()).then(|| {
        card_line(
            flux_renderer::Icon::ChevronRight,
            format!("{} · {how_it_went}", last.text),
            flux_renderer::CardTone::Plain,
        )
    })
}
