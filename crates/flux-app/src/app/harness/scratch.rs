//! A scratch folder for one test's files, and an app that watches a
//! config saved there.

use flux_types::num;

use crate::app::PopupState;
use crate::config::FluxConfig;

use super::test_app::{PROMPT, TestApp};

/// A folder for one test's session, removed when dropped.
pub(super) struct Scratch(std::path::PathBuf);

impl Scratch {
    pub(super) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("flux-session-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    pub(super) fn dir(&self) -> &std::path::Path {
        &self.0
    }
    /// The saved layout.
    pub(super) fn file(&self) -> std::path::PathBuf {
        self.0.join("last.toml")
    }
    pub(super) fn saved(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap()
    }
    pub(super) fn has(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }
    /// A folder inside, created.
    pub(super) fn folder(&self, name: &str) -> std::path::PathBuf {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    /// Make the config saved here read-only, as its owner may: Flux
    /// does not write over it.
    pub(super) fn lock_config(&self) {
        let file = self.0.join("config.toml");
        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).unwrap();
    }
    /// Save the shipped config here with the theme `name` named in
    /// place of the one it ships with.
    pub(super) fn name_theme(&self, name: &str) {
        let config = shipped_config_with(
            "name = \"tokyo-night-storm\"",
            &format!("name = \"{name}\""),
        );
        std::fs::write(self.0.join("config.toml"), config).unwrap();
    }
    /// Save a theme of the user's own here, "paper" (dark on
    /// `#fafafa`), and give its file.
    pub(super) fn paper(&self) -> std::path::PathBuf {
        let own = self.0.join("paper.toml");
        std::fs::write(&own, "background = \"#fafafa\"\nforeground = \"#111111\"\n").unwrap();
        own
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

pub(super) const SHIPPED_CONFIG: &str =
    include_str!("../../../../../resources/default-config.toml");

impl TestApp {
    /// An app following a config file in `scratch`, which holds the
    /// shipped config, with `scratch` as its themes folder too.
    pub(super) fn watching(scratch: &Scratch) -> Option<Self> {
        Self::watching_config(scratch, SHIPPED_CONFIG)
    }

    /// As [`Self::watching`], with `text` as the config: the file in
    /// `scratch`, and what the app starts with.
    pub(super) fn watching_config(scratch: &Scratch, text: &str) -> Option<Self> {
        let config = FluxConfig::from_str_for_test(text).unwrap();
        let mut t = Self::bare_with(|start| *start = config)?;
        t.app.new_tab();
        t.feed(0, PROMPT);
        std::fs::write(scratch.dir().join("config.toml"), text).unwrap();
        t.app
            .prefs
            .use_themes(crate::theme::Themes::with_dir(scratch.dir().to_path_buf()));
        let now = t.app.now();
        t.app
            .prefs
            .watch_config(scratch.dir().join("config.toml"), now);
        Some(t)
    }

    /// The moment Flux next looks at its files comes: it looks.
    /// (The alarm is brought forward to now, not the clock put
    /// ahead: that would run out the notices on show as well.)
    pub(super) fn look(&mut self) {
        let now = self.app.now();
        self.app.prefs.watch.as_mut().unwrap().due = now;
        self.app.run_timers(now);
    }

    /// The color drawn in an empty stretch of the pane.
    pub(super) fn pane_color(&mut self) -> [u8; 4] {
        self.app.update_display();
        let frame = self.app.view.renderer.as_mut().unwrap().capture().unwrap();
        frame.pixel(1500, 500)
    }
}

pub(super) fn shipped_config_with(change: &str, to: &str) -> String {
    assert!(
        SHIPPED_CONFIG.contains(change),
        "{change:?} is in the shipped config"
    );
    SHIPPED_CONFIG.replacen(change, to, 1)
}

/// The theme of that name that ships with Flux.
pub(super) fn built_in(name: &str) -> flux_types::ResolvedTheme {
    crate::theme::Themes::built_in().load(name).unwrap().theme
}

pub(super) fn rgb(color: flux_types::Color) -> [u8; 4] {
    let byte = |v: f32| num::u8_from_f32((v * 255.0).round());
    [byte(color.r), byte(color.g), byte(color.b), 255]
}

impl TestApp {
    pub(super) fn config_text(scratch: &Scratch) -> String {
        std::fs::read_to_string(scratch.dir().join("config.toml")).unwrap()
    }

    /// Save the config in `scratch` with its first `find` made `to`,
    /// as another program would, and let Flux look.
    pub(super) fn save_config(&mut self, scratch: &Scratch, find: &str, to: &str) {
        let text = Self::config_text(scratch).replacen(find, to, 1);
        std::fs::write(scratch.dir().join("config.toml"), text).unwrap();
        self.look();
    }

    pub(super) fn picker_open(&self) -> bool {
        matches!(self.app.overlays.popup, PopupState::Themes)
    }
}
