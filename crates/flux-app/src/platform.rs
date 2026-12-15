//! Platform abstraction for OS-specific paths and behavior.
//!
//! Each platform implements the Platform trait. The correct
//! implementation is selected at compile time via cfg.
//!
//! **Path ownership**: trait methods compute pure paths — no I/O, no
//! side effects. The free functions at the bottom of this file wrap the
//! trait methods with a `create_dir_all` call so the directory is
//! guaranteed to exist on first access. Named locations inside the base
//! directories (`themes_dir`, `history_file`, `crashes_dir`, …) also
//! live here so the on-disk layout is defined in exactly one place —
//! no other module may hardcode a path under a Flux directory.
//!
//! **XDG on macOS**: we deliberately use the Linux/XDG layout
//! (`~/.config`, `~/.local/share`, `~/.local/state`, `~/.cache`) on
//! macOS rather than `~/Library/Application Support` etc. This matches
//! the convention most CLI tools follow and makes dotfile sync across
//! macOS ↔ Linux machines simpler.

use std::path::{Path, PathBuf};

/// Platform-specific behavior. Each folder is `None` when the system
/// names none: the user has no home folder to put it in.
pub(crate) trait Platform {
    /// Directory for user config files (`config.toml`, themes, etc.)
    fn config_dir() -> Option<PathBuf>;

    /// Directory for durable user data (command history, saved
    /// sessions, persistent state that survives a crash).
    fn data_dir() -> Option<PathBuf>;

    /// Directory for transient app state (logs, crash dumps, PID
    /// files). Distinct from `data_dir` — state is recoverable
    /// metadata, data is user content.
    fn state_dir() -> Option<PathBuf>;

    /// Directory for regenerable caches (compiled themes, glyph
    /// snapshots, anything that can be rebuilt from scratch).
    fn cache_dir() -> Option<PathBuf>;
}

/// macOS platform.
#[cfg(target_os = "macos")]
pub(crate) struct CurrentPlatform;

#[cfg(target_os = "macos")]
impl Platform for CurrentPlatform {
    fn config_dir() -> Option<PathBuf> {
        // CLI tools on macOS conventionally use ~/.config
        dirs::home_dir().map(|home| home.join(".config/flux"))
    }

    fn data_dir() -> Option<PathBuf> {
        dirs::home_dir().map(|home| home.join(".local/share/flux"))
    }

    fn state_dir() -> Option<PathBuf> {
        // No XDG_STATE_HOME equivalent on macOS; mirror the Linux
        // convention so logs live alongside the config tree.
        dirs::home_dir().map(|home| home.join(".local/state/flux"))
    }

    fn cache_dir() -> Option<PathBuf> {
        dirs::home_dir().map(|home| home.join(".cache/flux"))
    }
}

/// Linux platform.
#[cfg(target_os = "linux")]
pub(crate) struct CurrentPlatform;

#[cfg(target_os = "linux")]
impl Platform for CurrentPlatform {
    fn config_dir() -> Option<PathBuf> {
        // XDG standard: $XDG_CONFIG_HOME or ~/.config
        dirs::config_dir()
            .or_else(|| dirs::home_dir().map(|home| home.join(".config")))
            .map(|dir| dir.join("flux"))
    }

    fn data_dir() -> Option<PathBuf> {
        dirs::data_dir()
            .or_else(|| dirs::home_dir().map(|home| home.join(".local/share")))
            .map(|dir| dir.join("flux"))
    }

    fn state_dir() -> Option<PathBuf> {
        // XDG_STATE_HOME or ~/.local/state
        dirs::state_dir()
            .or_else(|| dirs::home_dir().map(|home| home.join(".local/state")))
            .map(|dir| dir.join("flux"))
    }

    fn cache_dir() -> Option<PathBuf> {
        dirs::cache_dir()
            .or_else(|| dirs::home_dir().map(|home| home.join(".cache")))
            .map(|dir| dir.join("flux"))
    }
}

/// Windows platform (not yet implemented — placeholder).
#[cfg(target_os = "windows")]
pub struct CurrentPlatform;

#[cfg(target_os = "windows")]
impl Platform for CurrentPlatform {
    fn config_dir() -> Option<PathBuf> {
        // %APPDATA%\flux
        dirs::config_dir().map(|dir| dir.join("flux"))
    }

    fn data_dir() -> Option<PathBuf> {
        dirs::data_local_dir().map(|dir| dir.join("flux"))
    }

    fn state_dir() -> Option<PathBuf> {
        // Windows has no XDG state equivalent; use %LOCALAPPDATA%\flux\state
        // so logs stay local to the machine rather than roaming profiles.
        dirs::data_local_dir().map(|dir| dir.join("flux").join("state"))
    }

    fn cache_dir() -> Option<PathBuf> {
        // %LOCALAPPDATA%\flux\cache
        dirs::cache_dir().map(|dir| dir.join("flux"))
    }
}

/// Ensure the directory exists on disk. Logs a warning (not an error)
/// if creation fails — the caller will hit a clearer error message
/// when it tries to read or write the first file, and that's a better
/// place to handle the problem than the path-resolution helper.
fn ensure_dir(dir: &Path, label: &'static str) {
    if let Err(e) = std::fs::create_dir_all(dir) {
        log::warn!(
            "failed to create {} directory at {}: {}",
            label,
            dir.display(),
            e
        );
    }
}

/// Where a folder is said to be when the system names none. It is
/// under a file, so nothing can be made or found there: every read
/// and write fails with its own error, and nothing of the user's is
/// kept anywhere that is not theirs.
const NOWHERE: &str = "/dev/null/flux-no-home";

/// Check that the system names all four folders, before anything is
/// read or written. An error here stops Flux at startup.
pub(crate) fn require_dirs() -> anyhow::Result<()> {
    let found = [
        (CurrentPlatform::config_dir(), "config"),
        (CurrentPlatform::data_dir(), "data"),
        (CurrentPlatform::state_dir(), "state"),
        (CurrentPlatform::cache_dir(), "cache"),
    ];
    for (dir, label) in found {
        anyhow::ensure!(
            dir.is_some(),
            "no {label} folder: this user has no home folder (is HOME set?)"
        );
    }
    Ok(())
}

/// The folder the system named, or [`NOWHERE`] and an error in the
/// log. `main` has already refused to start without one (see
/// [`require_dirs`]), so the second is a bug.
fn found_or_nowhere(dir: Option<PathBuf>, label: &'static str) -> PathBuf {
    dir.unwrap_or_else(|| {
        log::error!(
            "no {label} folder: this user has no home folder; {NOWHERE} stands in, where nothing can be read or written"
        );
        PathBuf::from(NOWHERE).join(label)
    })
}

/// The user's config file. It exists after the first run, which
/// writes the commented default.
pub(crate) fn config_file() -> PathBuf {
    // Not `config_dir()`: naming the file must not create its folder.
    found_or_nowhere(CurrentPlatform::config_dir(), "config").join("config.toml")
}

#[cfg(target_os = "macos")]
const OPENER: &str = "open";
#[cfg(not(target_os = "macos"))]
const OPENER: &str = "xdg-open";

/// Hand a Cmd+clicked link to the desktop and return at once: a web
/// or mail address to whatever handles it, a file to the text editor
/// (on Linux: its folder, shown), a folder to the file manager.
/// Nothing here can run a file or an app that output merely named.
pub(crate) fn open_link(what: &crate::app::links::Open) -> std::io::Result<()> {
    use crate::app::links::Open;
    let refuse = |why: &str| {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            why.to_string(),
        ))
    };
    let (opener, args): (&str, Vec<std::ffi::OsString>) = match what {
        // The last check before the desktop has it: a web or mail
        // address and nothing else. A `file:` URL here would be
        // opened as if double-clicked — an app would run.
        Open::Url(url) => {
            let lower = url.to_ascii_lowercase();
            if !["https://", "http://", "mailto:"]
                .iter()
                .any(|scheme| lower.starts_with(scheme))
            {
                return refuse("not a web or mail address");
            }
            (OPENER, vec![url.into()])
        }
        Open::File(path) | Open::Folder(path) if !path.is_absolute() => {
            return refuse("not a full path");
        }
        // The text editor, by name: never whatever the file's type
        // is registered to (a script, an installer).
        #[cfg(target_os = "macos")]
        Open::File(path) => (OPENER, vec!["-t".into(), path.into()]),
        // Shown in the file manager, never opened: an app bundle is
        // a folder, and opening it would run it.
        #[cfg(target_os = "macos")]
        Open::Folder(path) => (OPENER, vec!["-R".into(), path.into()]),
        // `xdg-open` has no "as text" and no "reveal": a file's
        // folder is opened in its place, which runs nothing.
        #[cfg(not(target_os = "macos"))]
        Open::File(path) => match path.parent() {
            Some(folder) => (OPENER, vec![folder.into()]),
            None => return refuse("no folder to show"),
        },
        #[cfg(not(target_os = "macos"))]
        Open::Folder(path) => (OPENER, vec![path.into()]),
    };
    let mut child = std::process::Command::new(opener)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| std::io::Error::new(e.kind(), format!("could not run `{opener}`: {e}")))?;
    let shown = format!("{what:?}");
    std::thread::spawn(move || match child.wait() {
        Ok(status) if status.success() => {}
        Ok(status) => log::error!("opening {shown}: `{opener}` exited with {status}"),
        Err(e) => log::error!("opening {shown}: {e}"),
    });
    Ok(())
}

/// Hand `path` to the desktop's default text editor and return at
/// once. An error means the opener could not be started or the file
/// is not there; what the opener itself reports later is logged.
pub(crate) fn open_in_editor(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} does not exist", path.display()),
        ));
    }
    // macOS: `-t` picks the default text editor, whatever (if
    // anything) is registered for `.toml`.
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = std::process::Command::new("open");
        c.arg("-t");
        c
    };
    #[cfg(not(target_os = "macos"))]
    let mut command = std::process::Command::new("xdg-open");
    let opener = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        // Name the opener: a bare "No such file" would read as the
        // config file being the missing one.
        .map_err(|e| std::io::Error::new(e.kind(), format!("could not run `{opener}`: {e}")))?;
    // Reap it off the UI thread: some openers stay up as long as the
    // editor does.
    let shown = path.display().to_string();
    std::thread::spawn(move || match child.wait() {
        Ok(status) if status.success() => {}
        Ok(status) => log::error!("opening {shown}: the opener exited with {status}"),
        Err(e) => log::error!("opening {shown}: {e}"),
    });
    Ok(())
}

/// Get the config directory for the current platform, creating it if
/// necessary.
pub(crate) fn config_dir() -> PathBuf {
    let dir = found_or_nowhere(CurrentPlatform::config_dir(), "config");
    ensure_dir(&dir, "config");
    dir
}

/// Get the durable data directory (history, saved sessions).
pub(crate) fn data_dir() -> PathBuf {
    let dir = found_or_nowhere(CurrentPlatform::data_dir(), "data");
    ensure_dir(&dir, "data");
    dir
}

/// Get the app state directory (logs, crash dumps).
pub(crate) fn state_dir() -> PathBuf {
    let dir = found_or_nowhere(CurrentPlatform::state_dir(), "state");
    ensure_dir(&dir, "state");
    dir
}

/// Get the regenerable cache directory. F16 theme system is the
/// expected first consumer (compiled theme snapshots).
pub(crate) fn cache_dir() -> PathBuf {
    let dir = found_or_nowhere(CurrentPlatform::cache_dir(), "cache");
    ensure_dir(&dir, "cache");
    dir
}

// --- Named locations within the base directories (#57) ---
//
// All code that reads or writes a well-known file lives here, so the
// on-disk layout is defined in exactly one place:
//
//   config_dir/            config.toml, themes/, shell/
//   data_dir/              history, sessions/
//   state_dir/             crashes/ (rolling logs land here in F3)
//   cache_dir/             (reserved; compiled theme snapshots in F16)

/// Directory for user-supplied theme TOML files.
pub(crate) fn themes_dir() -> PathBuf {
    let dir = config_dir().join("themes");
    ensure_dir(&dir, "themes");
    dir
}

/// Directory the auto-injected shell integration scripts are written to.
pub(crate) fn shell_integration_dir() -> PathBuf {
    let dir = config_dir().join("shell");
    ensure_dir(&dir, "shell integration");
    dir
}

/// Path of the command history file (the file itself is created lazily
/// by `CommandHistory` on first append).
pub(crate) fn history_file() -> PathBuf {
    data_dir().join("history")
}

/// Directory for saved session state (v0.5 persistence).
pub(crate) fn sessions_dir() -> PathBuf {
    let dir = data_dir().join("sessions");
    ensure_dir(&dir, "sessions");
    dir
}

/// Directory for crash dumps (F3 writes here; rolling logs live next
/// to it in `state_dir`).
pub(crate) fn crashes_dir() -> PathBuf {
    let dir = state_dir().join("crashes");
    ensure_dir(&dir, "crashes");
    dir
}

/// Create the full on-disk directory tree. Called once at startup so a
/// first run leaves a complete, discoverable layout rather than dirs
/// appearing ad hoc as features first touch them.
pub(crate) fn ensure_layout() {
    themes_dir();
    shell_integration_dir();
    sessions_dir();
    crashes_dir();
    cache_dir();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::links::Open;

    /// The last check before the desktop has a link: only a web or
    /// mail address is handed over as a URL, and only a full path as
    /// a file or folder. (These return before anything is started.)
    #[test]
    fn the_opener_refuses_what_it_must_not_be_given() {
        for url in [
            "file:///System/Applications/Calculator.app",
            "file://evil.example/Applications/Calculator.app",
            "FILE:///x",
            "javascript:alert(1)",
            "-a Calculator",
            "",
        ] {
            assert!(open_link(&Open::Url(url.into())).is_err(), "{url:?}");
        }
        assert!(open_link(&Open::File("relative.txt".into())).is_err());
        assert!(open_link(&Open::Folder("-R".into())).is_err());
    }
}
