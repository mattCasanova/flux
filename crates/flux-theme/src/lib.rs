//! Themes: colors, and nothing but colors, each in a file of its own.
//!
//! `[theme] name = "…"` in the config picks one. A theme comes from
//! the set built into Flux, or from `<name>.toml` in the user's
//! themes folder. Built-in names win: a user file cannot replace one,
//! so "Tokyo Night" always means the same thing. To change a built-in
//! theme, copy it under a new name.
//!
//! A theme file is read leniently and reported strictly: every key
//! that can be used is used, and every key that cannot (a color that
//! does not parse, a key Flux does not know) is named, so that a
//! theme written by hand or by a program can be fixed line by line
//! with the window open.

mod built_in;
mod edit;
mod parse;
mod slot;

pub use built_in::BUILT_IN;
pub use edit::{edit_toml_file, set_in_place};
pub(crate) use parse::parse;
use parse::tidy;
pub use parse::{Loaded, line_of};
pub use slot::Slot;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use flux_types::{Color, ResolvedTheme};

/// The theme used when the config names none.
pub const DEFAULT_THEME: &str = "tokyo-night-storm";

/// The built-in theme whose sixteen colors a light theme borrows
/// when it does not set its own.
const LIGHT_STOCK: &str = "catppuccin-latte";

/// The largest theme file read. A real one is two or three kilobytes.
const MAX_FILE_BYTES: u64 = 256 * 1024;

/// The sixteen numbered colors, in order, as a theme file names them.
const ANSI_KEYS: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "bright_white",
];

/// True for a name that may be a theme's file name: letters, digits,
/// `-` and `_`. Never a path, so it cannot lead out of the folder.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The text of a theme file that sets every color of `theme`: what
/// colors set the old way in the config become when they are first
/// edited as a theme. Every chrome color is written, worked out or
/// not, so that the window looks the same the moment after as the
/// moment before.
///
/// An error, and no text, if a slot's color cannot be read: a theme
/// file is never written with a color guessed.
fn written_out(title: &str, theme: &ResolvedTheme) -> Result<String> {
    let mut text = format!("name = {}\n\n", toml_edit::Value::from(title));
    let line = |key: &str, color: Color| format!("{key} = \"{}\"\n", color.to_hex());
    let read = |slot: Slot| {
        slot.color_in(theme)
            .with_context(|| format!("the theme has no color for `{}`", slot.key()))
    };
    for slot in Slot::all() {
        if let Slot::Base(key) = slot {
            text.push_str(&line(key, read(slot)?));
        }
    }
    text.push_str(&line("block_header", theme.block_header));
    text.push_str("\n[ui]\n");
    for slot in Slot::all() {
        if let Slot::Ui(key) = slot {
            text.push_str(&line(key, read(slot)?));
        }
    }
    Ok(text)
}

/// Write `text` to `file`, which must not exist yet: a copy never
/// lands on a file of the user's, even one made a moment ago by
/// another window.
fn write_new(file: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)?;
    let written = out.write_all(text.as_bytes()).and_then(|()| out.sync_all());
    if written.is_err()
        && let Err(e) = std::fs::remove_file(file)
    {
        log::warn!("could not remove {}: {e}", file.display());
    }
    written
}

/// Where themes come from: the built-in set, and the user's folder
/// when there is one.
#[derive(Debug, Clone, Default)]
pub struct Themes {
    dir: Option<PathBuf>,
    /// The built-in themes whose name hides a file in `dir` that has
    /// been said: in the log by the listing, once in a run, or on
    /// screen by whoever asked `hidden_file`. Kept by the built-in's
    /// name, not the file's: `hidden_file` looks for `miami.toml` where
    /// the listing finds `Miami.toml`, one file on a disk that does not
    /// tell letter case apart.
    said_hidden: RefCell<BTreeSet<&'static str>>,
}

impl Themes {
    /// The built-in themes only.
    #[must_use]
    pub fn built_in() -> Self {
        Self::default()
    }

    /// The built-in themes, and the files in `dir`.
    #[must_use]
    pub const fn with_dir(dir: PathBuf) -> Self {
        Self {
            dir: Some(dir),
            said_hidden: RefCell::new(BTreeSet::new()),
        }
    }

    /// Load the theme called `name`: a built-in one, else
    /// `<name>.toml` in the user's folder. The error says what is
    /// wrong in a few words, cause first; the file's full path goes
    /// to the log, not into the message.
    ///
    /// # Errors
    ///
    /// The name is not a theme, the file cannot be read, or it does
    /// not parse.
    pub fn load(&self, name: &str) -> Result<Loaded> {
        // Letter case is not told apart: on a disk that does not tell
        // it apart either, `Tokyo-Night.toml` would otherwise stand
        // in for the built-in theme.
        if let Some((built_in, text)) = built_in_named(name) {
            return parse(text, built_in).with_context(|| format!("built-in theme {built_in}"));
        }
        if !plain_name(name) {
            bail!(
                "\"{}\" is not a theme name: use letters, digits, - and _",
                tidy(name, 30)
            );
        }
        // Naming what there is turns a typo into a one-line fix.
        let missing = || {
            anyhow::anyhow!(
                "no theme called \"{name}\" (there are: {})",
                self.names().join(", ")
            )
        };
        let Some(dir) = &self.dir else {
            return Err(missing());
        };
        let file = dir.join(format!("{name}.toml"));
        let unreadable = |e: std::io::Error| {
            log::warn!("could not read {}: {e}", file.display());
            anyhow::anyhow!("theme {name}: its file cannot be read ({})", e.kind())
        };
        let about = match std::fs::metadata(&file) {
            Ok(about) => about,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(missing()),
            Err(e) => return Err(unreadable(e)),
        };
        // Not a pipe or a device, and not huge: this runs before the
        // window opens, and must not wait on, or swallow, either.
        if !about.is_file() {
            bail!("theme {name}: {name}.toml is not a plain file");
        }
        if about.len() > MAX_FILE_BYTES {
            bail!(
                "theme {name}: {name}.toml is {} bytes, far too big for a theme",
                about.len()
            );
        }
        let text = std::fs::read_to_string(&file).map_err(unreadable)?;
        parse(&text, name).map_err(|e| {
            log::warn!("{} was not used: {e:#}", file.display());
            anyhow::anyhow!("theme {name}: {e:#}")
        })
    }

    /// Set one color of the theme in use and say which theme now
    /// holds it.
    ///
    /// The user's own theme is changed in its file, comments and all
    /// else kept (see [`edit_toml_file`]: a linked file stays a
    /// link, a read-only one is refused). A built-in theme is never
    /// changed: a copy of it is made in the user's folder, under a
    /// name not yet taken, and the color is set in the copy. With no
    /// theme named (`current` is `None`: colors set the old way, in
    /// the config), the colors in force are written out as a theme
    /// called `custom` first.
    ///
    /// # Errors
    ///
    /// There is no themes folder, the name is not a theme, a color
    /// in force cannot be read, or the file cannot be written.
    pub fn set_color(
        &self,
        current: Option<&str>,
        in_force: &ResolvedTheme,
        slot: Slot,
        color: Color,
    ) -> Result<String> {
        let dir = self
            .dir
            .as_ref()
            .context("there is no themes folder to save a theme in")?;
        let set = |document: &mut toml_edit::DocumentMut| -> Result<()> {
            let hex = toml_edit::Value::from(color.to_hex());
            let table: &mut dyn toml_edit::TableLike = match slot {
                Slot::Base(_) => document.as_table_mut(),
                Slot::Ui(_) => document
                    .entry("ui")
                    .or_insert(toml_edit::Item::Table(toml_edit::Table::new()))
                    .as_table_like_mut()
                    .context("`ui` is not a table")?,
            };
            set_in_place(table, slot.key(), hex)
        };
        let built_in = current.and_then(built_in_named);
        // A theme of the user's own: its file, in place.
        if let (Some(name), None) = (current, built_in) {
            let file = self
                .file_of(name)
                .with_context(|| format!("\"{}\" is not a theme name", tidy(name, 30)))?;
            edit_toml_file(&file, set).with_context(|| format!("theme {name}"))?;
            return Ok(name.to_string());
        }
        // Otherwise a new file, begun from what is in force.
        let (wanted, text) = match built_in {
            Some((base, text)) => {
                let title = parse(text, base)?.title;
                let mut document: toml_edit::DocumentMut = text
                    .parse()
                    .with_context(|| format!("built-in theme {base} does not parse"))?;
                *document.entry("name").or_insert(toml_edit::Item::None) =
                    toml_edit::value(format!("{title} (custom)"));
                (format!("{base}-custom"), document.to_string())
            }
            None => ("custom".to_string(), written_out("Custom", in_force)?),
        };
        let mut document: toml_edit::DocumentMut =
            text.parse().context("the new theme does not parse")?;
        set(&mut document)?;
        std::fs::create_dir_all(dir)
            .with_context(|| format!("making the themes folder {}", dir.display()))?;
        // A name can be taken between looking and writing (another
        // window): the write refuses a file that is there, and the
        // next free name is tried.
        for _ in 0..8 {
            let name = self.free_name(&wanted)?;
            let file = dir.join(format!("{name}.toml"));
            match write_new(&file, &document.to_string()) {
                Ok(()) => return Ok(name),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e).with_context(|| format!("writing {}", file.display())),
            }
        }
        bail!("could not find a free name for the new theme")
    }

    /// Remove a theme file Flux made a moment ago and cannot use
    /// after all. Only ever called with a name `set_color` returned
    /// for a new file.
    pub fn discard(&self, name: &str) {
        let Some(file) = self.file_of(name) else {
            log::error!("asked to discard {name:?}, which is not a theme file");
            return;
        };
        if let Err(e) = std::fs::remove_file(&file) {
            log::warn!("could not remove {}: {e}", file.display());
        }
    }

    /// `wanted`, or `wanted-2`, `wanted-3`, …: the first that is not
    /// a theme already, so a copy never lands on a file of the user's.
    fn free_name(&self, wanted: &str) -> Result<String> {
        let taken = self.names();
        (1..1000)
            .map(|n| match n {
                1 => wanted.to_string(),
                n => format!("{wanted}-{n}"),
            })
            .find(|name| !taken.iter().any(|t| t.eq_ignore_ascii_case(name)))
            .with_context(|| format!("no free theme name left after {wanted}-999"))
    }

    /// The file a theme called `name` is read from: `None` for a
    /// built-in theme, for a name that cannot be a file's, and when
    /// there is no themes folder. The file need not exist.
    pub fn file_of(&self, name: &str) -> Option<PathBuf> {
        if built_in_named(name).is_some() || !plain_name(name) {
            return None;
        }
        Some(self.dir.as_ref()?.join(format!("{name}.toml")))
    }

    /// Every theme name that can be loaded: built-in ones first, in
    /// their own order, then the user's by name. Only names `load`
    /// would take, and never a second spelling of a built-in one.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = BUILT_IN.iter().map(|(name, _)| name.to_string()).collect();
        let Some(dir) = &self.dir else {
            return names;
        };
        let mut own = match std::fs::read_dir(dir) {
            Ok(entries) => entries
                .filter_map(|entry| theme_name(&entry.ok()?.path()))
                .filter(|name| plain_name(name) && !self.hidden(dir, name))
                .collect::<Vec<_>>(),
            Err(e) => {
                log::warn!("could not list themes in {}: {e}", dir.display());
                Vec::new()
            }
        };
        own.sort();
        names.extend(own);
        names
    }

    /// True when a built-in theme has `name`, so that the user's file
    /// `<name>.toml` in `dir` is never used; the log names it (see
    /// [`Self::say_hidden`]).
    fn hidden(&self, dir: &Path, name: &str) -> bool {
        let Some((built_in, _)) = built_in_named(name) else {
            return false;
        };
        self.say_hidden(built_in, &dir.join(format!("{name}.toml")));
        true
    }

    /// The name of the user's file that the built-in theme called
    /// `name` hides (`miami.toml`): a file of the built-in's name in
    /// the themes folder, which is not used while a built-in theme has
    /// that name. `None` for a name no built-in theme has, with no
    /// themes folder, or with no such file. One look for that one
    /// file, not a listing of the folder. The caller tells the user,
    /// so the listing does not log it again in this run.
    pub fn hidden_file(&self, name: &str) -> Option<String> {
        let (built_in, _) = built_in_named(name)?;
        let file = format!("{built_in}.toml");
        if !self.dir.as_ref()?.join(&file).is_file() {
            return None;
        }
        self.said_hidden.borrow_mut().insert(built_in);
        Some(file)
    }

    /// Warn that `file` is not used because the built-in theme
    /// `built_in` has its name, and say how to use it: the first time
    /// in a run for that name, and not again.
    fn say_hidden(&self, built_in: &'static str, file: &Path) {
        if self.said_hidden.borrow_mut().insert(built_in) {
            log::warn!(
                "{} is not used: the built-in theme {built_in} has its name. \
                 Rename the file ({built_in}-own.toml, say) and name that in [theme] to use it",
                file.display()
            );
        }
    }
}

/// The built-in theme called `name`, letter case not told apart,
/// with its file's text.
fn built_in_named(name: &str) -> Option<&'static (&'static str, &'static str)> {
    BUILT_IN
        .iter()
        .find(|(built_in, _)| built_in.eq_ignore_ascii_case(name))
}

/// The theme name a file stands for, if it is a theme file.
fn theme_name(path: &Path) -> Option<String> {
    if path.extension()? != "toml" || !path.is_file() {
        return None;
    }
    Some(path.file_stem()?.to_str()?.to_string())
}

#[cfg(test)]
mod tests;
