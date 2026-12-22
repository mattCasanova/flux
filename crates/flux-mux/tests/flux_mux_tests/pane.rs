use std::path::{Path, PathBuf};

use flux_mux::{Mux, Tab};

const HOME: &str = "/Users/someone";

// What the pane a tab opens with, in `folder`, is called.
fn title(folder: Option<&str>) -> String {
    let mux = Mux::new(folder.map(PathBuf::from));
    let pane = mux
        .current_tab()
        .and_then(Tab::focused)
        .unwrap_or_else(|| panic!("a new mux has a tab with a pane"));
    pane.title(Some(Path::new(HOME)))
}

#[test]
fn a_folder_is_called_by_its_last_name() {
    assert_eq!(title(Some("/Users/someone/src/flux")), "flux");
}

#[test]
fn home_is_a_tilde() {
    assert_eq!(title(Some(HOME)), "~");
}

#[test]
fn the_root_is_a_slash() {
    assert_eq!(title(Some("/")), "/");
}

#[test]
fn a_pane_with_no_folder_is_a_shell() {
    assert_eq!(title(None), "shell");
}
