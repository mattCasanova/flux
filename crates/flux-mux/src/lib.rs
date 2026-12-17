//! Mux state — tabs, panes, and the split tree (#40, v0.4).
//!
//! A crate of its own so that the model cannot come to depend on the
//! window or the renderer: it needs only the terminal, the input
//! editor and plain geometry.
//!
//! The App owns a `MuxState`; every keystroke, PTY read, and render
//! goes through the focused pane of the current tab. A tab holds a
//! binary tree of panes (`WezTerm`'s shape): leaves are shells or
//! surfaces (a rect Flux draws into, with no shell), inner nodes are
//! splits with an axis and a ratio. Viewports are computed by walking
//! the tree over the content rectangle.

mod clipboard;
mod divider;
pub mod layout;
mod name;
mod pane;
mod state;
mod tab;
mod tree;

pub use clipboard::{CLIPBOARD_WINDOW, ClipboardWrite, ClipboardWrites};
pub use divider::{Divider, DividerMove, PaneFloor};
pub use layout::{Layout, NodeLayout, TabLayout, Within};
pub use name::{MOST_NAME_CHARS, may_be_in_a_name};
pub use pane::{
    Activity, ClipboardRefusals, ECHO_WINDOW, NAME_SETTLE, NewPane, Pane, QUIET_AFTER,
    TITLE_SETTLE, activity,
};
pub use state::{GroupView, GroupsFull, MuxState, TabsFull};
pub use tab::{Attention, Page, Tab};
pub use tree::{Leaf, PaneNode, SPLIT_GUTTER, SplitAxis, Surface, split_gutter};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod seam {
    /// The reason this crate exists: the model must not reach for the
    /// window or the GPU. A dependency added here by mistake fails
    /// this test, with the reason, before it fails a design.
    #[test]
    fn the_model_names_no_window_or_gpu_package() {
        let manifest = include_str!("../Cargo.toml");
        let deps = manifest
            .split("[dependencies]")
            .nth(1)
            .expect("the manifest has a [dependencies] table");
        for banned in ["winit", "wgpu", "flux-renderer", "flux-app", "arboard"] {
            assert!(
                !deps.contains(banned),
                "flux-mux must not depend on {banned}: it is the model, not the view"
            );
        }
    }
}
