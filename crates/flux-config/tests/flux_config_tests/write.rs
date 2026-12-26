use std::sync::mpsc::channel;

use flux_config::rows::SIDEBAR_WIDTH;
use flux_config::{SettingsFile, read};
use flux_testdir::Scratch;

#[test]
fn the_width_saved_is_the_width_read_back_and_the_rest_of_the_file_stands() {
    let before =
        "# mine\n[window]\ntitle = \"Flux\" # short\n\n[sidebar]\nvisible = false\nwidth = 200\n";
    let scratch = Scratch::with_files("config-save-width", &[("config.toml", before)]);
    let file = scratch.path().join("config.toml");
    let (reports, arriving) = channel();
    let settings = SettingsFile::open(file.clone(), move |written| {
        let _unheard = reports.send(written);
    })
    .unwrap_or_else(|error| panic!("{error}"));
    assert!(settings.save(vec![SIDEBAR_WIDTH.set_to(300.0)]));
    let written = arriving.recv().unwrap_or_else(|error| panic!("{error}"));
    assert!(written.result.is_ok(), "{:?}", written.result);

    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(text, before.replacen("width = 200", "width = 300", 1));
    let loaded = read(&file)
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no file"));
    assert!((loaded.config.sidebar.width - 300.0).abs() < f32::EPSILON);
    assert!(!loaded.config.sidebar.shown);
    assert_eq!(loaded.problems, []);
}

#[test]
fn a_settings_file_dropped_has_saved_what_it_was_asked_to() {
    let scratch = Scratch::with_files(
        "config-save-width-drop",
        &[("config.toml", "[theme]\nname = \"nord\"\n")],
    );
    let file = scratch.path().join("config.toml");
    let settings =
        SettingsFile::open(file.clone(), |_| {}).unwrap_or_else(|error| panic!("{error}"));
    assert!(settings.save(vec![SIDEBAR_WIDTH.set_to(300.0)]));
    drop(settings);
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(text, "[theme]\nname = \"nord\"\n\n[sidebar]\nwidth = 300\n");
}
