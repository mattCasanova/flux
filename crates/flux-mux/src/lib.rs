mod constants;
mod divider;
mod error;
mod mux;
mod pane;
mod tab;
mod toward;
mod tree;

pub use divider::{Divider, DividerMove};
pub use error::{NoSplit, TabsFull};
pub use mux::{Mux, Step};
pub use pane::{Pane, PaneId};
pub use tab::{Tab, TabId};
pub use toward::Toward;
pub use tree::{Axis, Gap};

#[cfg(test)]
mod seam {
    // The reason this crate exists, as in the old Flux: the model must
    // not reach for the window or the GPU. A dependency added here by
    // mistake fails this test before it fails a design.
    #[test]
    fn the_model_names_no_window_or_gpu_crate() {
        let manifest = include_str!("../Cargo.toml");
        for banned in [
            "winit",
            "wgpu",
            "flux-renderer",
            "flux-window",
            "flux-views",
        ] {
            assert!(
                !manifest.contains(banned),
                "flux-mux must not depend on {banned}: it is the model, not the view"
            );
        }
    }
}
