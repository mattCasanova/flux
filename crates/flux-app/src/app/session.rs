//! The last session: the layout of tabs and splits is written when
//! Flux quits and read back at the next launch (`[session] restore`).
//! Shells start fresh in the folders the old ones were in; what they
//! were running, and their scrollback, are not kept.
//!
//! The file is taken, not just read: it is removed as soon as it has
//! been loaded. If Flux then dies without quitting cleanly, the next
//! launch starts fresh sooner than bring back a session from before
//! the one that was lost.

use std::path::Path;

use anyhow::{Context, Result};
use flux_renderer::NoticeTone;
use flux_terminal::SpawnSpec;

use super::App;
use crate::mux::Layout;

impl App {
    /// Write the layout to `file` on the way out. With no tabs left
    /// (the last one was closed) there is nothing to come back to and
    /// the file is removed. So is a file that could not be replaced:
    /// an old layout must never pass for the latest.
    pub(crate) fn save_session(&self, file: &Path) {
        if let Err(e) = self.try_save_session(file) {
            log::error!("could not save the session to {}: {e:#}", file.display());
            remove(file);
        }
    }

    fn try_save_session(&self, file: &Path) -> Result<()> {
        if !self.config.session.restore {
            return Ok(());
        }
        let Some(layout) = self.mux.layout() else {
            remove(file);
            return Ok(());
        };
        let text = layout.to_toml()?;
        // Written beside the file and moved over it, so a crash
        // part-way cannot leave half a layout.
        let partial = file.with_extension("toml.partial");
        std::fs::write(&partial, text).with_context(|| format!("writing {}", partial.display()))?;
        std::fs::rename(&partial, file).with_context(|| format!("replacing {}", file.display()))
    }

    /// At launch: open the tabs saved in `file`, if restoring is on
    /// and there is such a file. True when tabs were opened. A file
    /// that cannot be used is said on screen and logged, and the
    /// caller opens a plain first tab.
    pub(crate) fn restore_session(&mut self, file: &Path) -> bool {
        if !self.config.session.restore {
            return false;
        }
        let layout = match take_layout(file) {
            Ok(Some(layout)) => layout,
            Ok(None) => return false,
            Err(e) => {
                self.report_failed_restore(&e);
                return false;
            }
        };
        // A folder may have gone since it was saved. One missing
        // folder must not cost the whole session: that pane starts
        // where the domain picks, and the count is reported.
        let mut folders = Vec::new();
        collect_folders(&layout, &mut |folder| {
            folders.push(folder.map(Path::to_path_buf))
        });
        let mut gone = 0;
        let mut panes = Vec::new();
        for folder in folders {
            let cwd = folder.clone().filter(|folder| folder.is_dir());
            if folder.is_some() && cwd.is_none() {
                gone += 1;
            }
            panes.push(self.new_pane(SpawnSpec {
                cwd,
                ..SpawnSpec::default()
            }));
        }
        // `restore` asks for panes in the order of the walk above.
        let mut panes = panes.into_iter();
        let result = self.mux.restore(&layout, |_| {
            panes
                .next()
                .expect("one pane was prepared for each the layout holds")
        });
        if let Err(e) = result {
            self.report_failed_restore(&e);
            return false;
        }
        if gone > 0 {
            let (folders, panes) = if gone == 1 {
                ("folder is", "that pane")
            } else {
                ("folders are", "those panes")
            };
            self.flash_notice(
                format!(
                    "session restored — {gone} {folders} gone; {panes} opened in the default folder"
                ),
                NoticeTone::Info,
            );
        }
        true
    }

    fn report_failed_restore(&mut self, error: &anyhow::Error) {
        log::error!("could not restore the last session: {error:#}");
        let why: String = format!("{error:#}").chars().take(80).collect();
        self.flash_notice(
            format!("could not restore the last session: {why}"),
            NoticeTone::Warning,
        );
    }
}

/// Read the layout in `file` and remove the file. `None` when there
/// is no file: the usual case after closing the last tab, or on a
/// first run.
fn take_layout(file: &Path) -> Result<Option<Layout>> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            remove(file);
            return Err(e).with_context(|| format!("reading {}", file.display()));
        }
    };
    remove(file);
    Layout::from_toml(&text).map(Some)
}

/// Remove `file`; its absence is fine, any other failure is logged.
fn remove(file: &Path) {
    match std::fs::remove_file(file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::error!("could not remove {}: {e}", file.display()),
    }
}

/// Call `each` with every pane's folder, in the order `restore` asks
/// for panes: tab by tab, first child before second.
fn collect_folders(layout: &Layout, each: &mut impl FnMut(Option<&Path>)) {
    use crate::mux::NodeLayout;
    fn walk(node: &NodeLayout, each: &mut impl FnMut(Option<&Path>)) {
        match node {
            NodeLayout::Pane { cwd } => each(cwd.as_deref()),
            NodeLayout::Split { first, second, .. } => {
                walk(first, each);
                walk(second, each);
            }
        }
    }
    for tab in &layout.tabs {
        walk(&tab.root, each);
    }
}
