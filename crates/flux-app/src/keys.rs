//! The keymap, as the app names it. The chords and the actions live
//! in `flux-keys`, which a test can call with no window.

pub(crate) use flux_keys::{
    Action, Area, Category, Chord, KeySpec, Keymap, blocks, edit, groups, panes, retired_in,
    scroll, tabs, view,
};

#[cfg(test)]
pub(crate) use flux_keys::NO_DEFAULT_CHORD;
