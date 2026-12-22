use std::path::PathBuf;

use flux_config::{file_in, themes_in};

#[test]
fn the_file_and_the_themes_sit_in_the_folder() {
    let folder = PathBuf::from("/Users/someone/.config/flux");
    assert_eq!(
        file_in(&folder),
        PathBuf::from("/Users/someone/.config/flux/config.toml")
    );
    assert_eq!(
        themes_in(&folder),
        PathBuf::from("/Users/someone/.config/flux/themes")
    );
}
