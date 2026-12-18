//! The keymap: which chord runs which action, from the defaults plus
//! the `[keys]` overrides.

use std::collections::HashMap;
use std::hash::BuildHasher;

use flux_types::{Key, Modifiers};

use super::Action;
use super::chord::Chord;
use super::defaults::DefaultChords;

/// What is said of `name`, a name `[keys]` takes no more, whose key
/// `now` has.
fn retired(name: &str, now: Action) -> String {
    format!(
        "[keys] {name} is no longer an action: its key goes to {} now",
        now.name()
    )
}

/// What is said of each name in `overrides` that `[keys]` takes no
/// more (`tab_1`), in the order of the names: each with the action
/// that has its key now. They are ignored; this is for the screen.
#[must_use]
pub fn retired_in<S: BuildHasher>(overrides: &HashMap<String, String, S>) -> Vec<String> {
    let mut names: Vec<&String> = overrides.keys().collect();
    names.sort_unstable();
    let said = names.into_iter().filter_map(|name| {
        let now = Action::replacing(name)?;
        Some(retired(name, now))
    });
    said.collect()
}

/// Chord → action lookup, built from defaults + `[keys]` overrides.
#[derive(Debug, Clone)]
pub struct Keymap {
    /// Which chord runs which action.
    pub(super) bindings: HashMap<Chord, Action>,
    /// The chord shown for an action in the cheat sheet and palette.
    /// A default may bind extra chords to the same action (`cmd+=`,
    /// `cmd++` and `cmd+shift++` all grow the text); the first one
    /// bound is the one named.
    primary: HashMap<Action, Chord>,
}

impl Keymap {
    /// Platform defaults: Cmd-based on macOS, Ctrl(+Shift) elsewhere.
    #[must_use]
    pub fn defaults() -> Self {
        Self::defaults_for(cfg!(target_os = "macos"))
    }

    /// Defaults for a given platform — split out so tests can check
    /// BOTH layouts on any host (a Linux-only chord collision reached
    /// CI once; see `defaults_have_no_collisions_on_either_platform`).
    ///
    /// The layout (keymap pass, 2026-11) follows Omarchy's window keys,
    /// one leader per platform:
    ///
    /// - `leader` — Cmd on macOS; Ctrl+Shift on Linux, where Super
    ///   belongs to the compositor and plain Ctrl must reach the shell.
    /// - `sibling` — the leader's second tier (Cmd+Shift / Ctrl+Alt):
    ///   the same idea on the other axis. Split right → split down,
    ///   close pane → close tab, panes → blocks, copy → copy block.
    ///
    /// Arrows with the leader move between panes; Enter with the
    /// leader splits; W with the leader closes the thing in front of
    /// you (the pane, or the tab when it is the last pane).
    ///
    /// # Panics
    ///
    /// A default chord that does not parse, or two defaults on one
    /// chord. The test of both layouts fails before that ships.
    #[must_use]
    pub fn defaults_for(mac: bool) -> Self {
        let keys = DefaultChords::of(mac);
        let mut map = Self {
            bindings: HashMap::new(),
            primary: HashMap::new(),
        };
        #[expect(
            clippy::expect_used,
            clippy::panic,
            reason = "every default chord is written out in `DefaultChords`' tables, and the test `defaults_have_no_collisions_on_either_platform` builds both layouts: one that does not parse, or is bound twice, fails that test and is never shipped"
        )]
        let mut bind = |action: Action, chord: String| {
            let chord = Chord::parse(&chord).expect("default chord parses");
            map.primary.entry(action).or_insert_with(|| chord.clone());
            if let Some(prev) = map.bindings.insert(chord, action) {
                panic!("default chord collision: {prev:?} and {action:?}");
            }
        };
        let groups = [
            keys.tabs(),
            keys.groups(),
            keys.panes_and_blocks(),
            keys.edit_and_scroll(),
            keys.view(),
        ];
        for (action, chord) in groups.into_iter().flatten() {
            bind(action, chord);
        }
        map
    }

    /// Apply `[keys]` overrides. Each entry rebinds one action; an
    /// empty string unbinds it. Problems are logged, never fatal.
    ///
    /// The entries are applied in the order of their action names,
    /// so when two of them claim one chord the later name takes it,
    /// the same on every run (a hash map's own order changes from
    /// run to run).
    #[must_use]
    pub fn with_overrides(mut self, overrides: &HashMap<String, String>) -> Self {
        let mut by_name: Vec<(&String, &String)> = overrides.iter().collect();
        by_name.sort_unstable();
        for (name, chord_text) in by_name {
            let Some(action) = Action::from_name(name) else {
                match Action::replacing(name) {
                    Some(now) => log::warn!("{}; ignoring", retired(name, now)),
                    None => log::warn!("[keys] unknown action {name:?}; ignoring"),
                }
                continue;
            };
            let unbind = chord_text.trim().is_empty();
            let parsed = if unbind {
                None
            } else {
                match Chord::parse(chord_text) {
                    Ok(chord) => Some(chord),
                    Err(e) => {
                        log::warn!("[keys] {name}: {e}; keeping default");
                        continue;
                    }
                }
            };
            // Only now drop the action's current binding(s).
            self.bindings.retain(|_, a| *a != action);
            self.primary.remove(&action);
            if let Some(chord) = parsed {
                self.primary.insert(action, chord.clone());
                if let Some(prev) = self.bindings.insert(chord.clone(), action) {
                    log::warn!(
                        "[keys] {name} = {chord_text:?} takes over the chord from {}",
                        prev.name()
                    );
                    // The loser may have other chords left; name one
                    // of those, or nothing.
                    if self.primary.get(&prev) == Some(&chord) {
                        self.primary.remove(&prev);
                        let fallback = self
                            .bindings
                            .iter()
                            .filter(|(_, a)| **a == prev)
                            .map(|(c, _)| c.clone())
                            .min_by_key(Chord::to_config_string);
                        if let Some(fallback) = fallback {
                            self.primary.insert(prev, fallback);
                        }
                    }
                }
            }
        }
        self
    }

    /// The action bound to a key press.
    ///
    /// `logical` is the key as typed (Shift already applied: `!`, `{`);
    /// `unmodified` is the same physical key with no modifiers (`1`,
    /// `[`).
    ///
    /// The logical key is matched first, exactly as before. Chords are
    /// written against the base key (`ctrl+shift+1`), though, and with
    /// Shift held the logical key is the symbol — so every shifted
    /// digit and punctuation chord was dead (on Linux: tab 1–9 and
    /// prev/next tab). When Shift turned the key into a non-letter,
    /// the unmodified key gets a second try.
    ///
    /// The second try is kept that narrow on purpose:
    /// - letters never need it (they are lowercased), and skipping
    ///   them keeps layouts where modifiers remap letters ("Dvorak –
    ///   QWERTY ⌘") from firing chords on the wrong physical key;
    /// - both keys must be characters — on Linux the unmodified form
    ///   of numpad 9 is `PageUp`, which must not scroll when a 9 is typed.
    #[must_use]
    pub fn action_for(&self, logical: &Key, unmodified: &Key, mods: Modifiers) -> Option<Action> {
        let lookup = |key: &Key| {
            Chord::from_event(key, mods).and_then(|chord| self.bindings.get(&chord).copied())
        };
        lookup(logical).or_else(|| {
            let shifted_symbol = mods.shift_key()
                && matches!(logical, Key::Character(s) if !s.chars().any(char::is_alphabetic))
                && matches!(unmodified, Key::Character(_));
            shifted_symbol.then(|| lookup(unmodified)).flatten()
        })
    }

    /// The chord to show for an action, if it has one: the first
    /// default bound to it, or the user's override.
    #[must_use]
    pub fn chord_for(&self, action: Action) -> Option<&Chord> {
        self.primary.get(&action)
    }

    /// The chord as `[keys]` spells it (`cmd+shift+up`). None if unbound.
    #[cfg(test)]
    pub(super) fn chord_of(&self, action: Action) -> Option<String> {
        self.chord_for(action).map(Chord::to_config_string)
    }

    /// The chord as people read it (`Cmd+Shift+Up`), for the cheat
    /// sheet and the command palette. None if unbound.
    #[must_use]
    pub fn chord_label(&self, action: Action) -> Option<String> {
        self.chord_for(action).map(Chord::to_label)
    }

    /// Every action has a chord but those on [`NO_DEFAULT_CHORD`],
    /// which have none.
    ///
    /// [`NO_DEFAULT_CHORD`]: super::NO_DEFAULT_CHORD
    #[cfg(test)]
    pub(super) fn binds_as_agreed(&self) -> bool {
        let unbound = super::NO_DEFAULT_CHORD;
        Action::ALL
            .iter()
            .all(|a| self.chord_of(*a).is_some() != unbound.contains(a))
    }
}
