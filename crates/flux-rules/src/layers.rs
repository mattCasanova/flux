//! The view holds no model, and the model no view.
//!
//! The renderer draws what it is handed and knows nothing of panes,
//! shells or keys. Inside the app, the files that are model code
//! (config, settings, themes, the keymap) are to move to a crate of
//! their own; until they do, they are held to what that crate will
//! be held to. See `docs/architecture-rules.md`, rule 4.

use crate::known::{self, Found, Known, line};
use crate::source::SourceFile;

/// The crates the renderer may not name.
const ABOVE_THE_RENDERER: [&str; 5] = [
    "flux_mux",
    "flux_terminal",
    "flux_input",
    "flux_shell",
    "flux_app",
];

/// Rule 4. The renderer names nothing of the model crates, tests
/// included. (Cargo already refuses it: they are not among its
/// dependencies, by rule 1. This says so of the source.)
#[test]
fn the_renderer_names_no_model_crate() {
    let found: Vec<Found> = known::flux_files()
        .filter(|file| file.name.starts_with("crates/flux-renderer/"))
        .flat_map(|file| {
            known::uses(file, &ABOVE_THE_RENDERER, true)
                .into_iter()
                .map(|(at, what)| Found::at(file, at, &what))
        })
        .collect();
    let faults = known::faults(&found, &[]);
    assert!(
        faults.is_empty(),
        "the renderer names a crate above it:\n{}",
        faults.join("\n")
    );
}

/// Whether the file is model code inside the app: config, settings,
/// themes, the keymap, and the bytes a key sends.
fn is_model(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("crates/flux-app/src/") else {
        return false;
    };
    let top = rest.split('/').next().unwrap_or(rest);
    let top = top.strip_suffix(".rs").unwrap_or(top);
    matches!(top, "config" | "settings" | "theme" | "keys" | "key_bytes")
}

/// Whether the model file may name `winit::keyboard`: the keymap
/// and the key encoder are written in winit's key names.
fn reads_keys(name: &str) -> bool {
    let rest = name.strip_prefix("crates/flux-app/src/").unwrap_or(name);
    rest == "keys.rs" || rest == "key_bytes.rs" || rest.starts_with("keys/")
}

/// The view and window code a model file names, tests included.
fn view_in_model(file: &SourceFile) -> Vec<Found> {
    let text = file.squeezed.text();
    let keys_only = |at: usize| {
        let rest = text.get(at..).unwrap_or("");
        reads_keys(&file.name) && rest.starts_with("winit::keyboard")
    };
    known::uses(file, &["wgpu", "flux_renderer", "winit"], true)
        .into_iter()
        .filter(|(at, what)| !(what == "`winit`" && keys_only(*at)))
        .map(|(at, what)| Found::at(file, at, &what))
        .collect()
}

/// What today's model files still take from the renderer. Each goes
/// when the file moves to the model crate; nothing is added.
const STILL_THERE: [Known; 7] = [
    line(
        "crates/flux-app/src/config.rs",
        "pub(crate) fn look(&self) -> flux_renderer::CursorStyle {",
        "`CursorConfig::look` turns the config's word into the renderer's cursor shape; it moves to the app side",
    ),
    line(
        "crates/flux-app/src/config.rs",
        "\"underline\" => flux_renderer::CursorStyle::Underline,",
        "the same function, `look`",
    ),
    line(
        "crates/flux-app/src/config.rs",
        "flux_renderer::CursorStyle::Block",
        "the same function, `look`: the `block` arm, and the unknown word that is drawn as a block",
    )
    .times(2),
    line(
        "crates/flux-app/src/settings/control.rs",
        "use flux_renderer::{Control, RowPart};",
        "a settings row is built straight into the renderer's row type; to be split into a model row and its drawing",
    ),
    line(
        "crates/flux-app/src/settings/state.rs",
        "use flux_renderer::{PageRow, PageView};",
        "the settings page builds the renderer's page view itself; to be split the same way",
    ),
    line(
        "crates/flux-app/src/config/tests/usable.rs",
        "use flux_renderer::CursorStyle;",
        "the test of `CursorConfig::look`; it moves with the function",
    ),
    line(
        "crates/flux-app/src/settings/tests.rs",
        "use flux_renderer::{Control, RowPart};",
        "the tests of the settings rows; they move with the rows",
    ),
];

/// Rule 4. The app's model files import nothing from the GPU, the
/// renderer or the window, but for `winit::keyboard` in the keymap
/// and the key encoder.
#[test]
fn the_model_files_of_the_app_name_no_view() {
    let found: Vec<Found> = known::flux_files()
        .filter(|file| is_model(&file.name))
        .flat_map(view_in_model)
        .collect();
    assert!(
        found.len() >= STILL_THERE.len(),
        "the model files were not read"
    );
    let faults = known::faults(&found, &STILL_THERE);
    assert!(
        faults.is_empty(),
        "model code in the app (config, settings, theme, keys) names the view:\n{}",
        faults.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_files_are_known_by_where_they_are() {
        for model in [
            "crates/flux-app/src/config.rs",
            "crates/flux-app/src/config/edit.rs",
            "crates/flux-app/src/config/tests/edit.rs",
            "crates/flux-app/src/settings.rs",
            "crates/flux-app/src/settings/control.rs",
            "crates/flux-app/src/theme.rs",
            "crates/flux-app/src/theme/user.rs",
            "crates/flux-app/src/keys.rs",
            "crates/flux-app/src/keys/chord.rs",
            "crates/flux-app/src/key_bytes.rs",
        ] {
            assert!(is_model(model), "{model}");
        }
        for other in [
            "crates/flux-app/src/app/settings.rs",
            "crates/flux-app/src/app/settings/input.rs",
            "crates/flux-app/src/theme_picker.rs",
            "crates/flux-app/src/configure.rs",
            "crates/flux-app/src/main.rs",
            "crates/flux-mux/src/config.rs",
        ] {
            assert!(!is_model(other), "{other}");
        }
    }

    #[test]
    fn the_view_in_a_model_file_is_found() {
        let found = |name: &str, text: &str| view_in_model(&SourceFile::of(name, text)).len();
        let config = "crates/flux-app/src/config.rs";
        assert_eq!(found(config, "use flux_renderer::Color;\n"), 1);
        assert_eq!(found(config, "fn a(d: &wgpu::Device) {}\n"), 1);
        assert_eq!(found(config, "use winit::keyboard::Key;\n"), 1);
        assert_eq!(found(config, "use flux_types::Color;\n// wgpu\n"), 0);
        assert_eq!(
            found(
                config,
                "#[cfg(test)]\nmod tests {\n    use flux_renderer::Color;\n}\n"
            ),
            1
        );
    }

    #[test]
    fn the_keymap_may_name_keys_and_nothing_else_of_the_window() {
        let found = |name: &str, text: &str| view_in_model(&SourceFile::of(name, text)).len();
        for keys in [
            "crates/flux-app/src/keys.rs",
            "crates/flux-app/src/keys/chord.rs",
            "crates/flux-app/src/key_bytes.rs",
        ] {
            assert_eq!(found(keys, "use winit::keyboard::{Key, NamedKey};\n"), 0);
            assert_eq!(found(keys, "use winit::event::KeyEvent;\n"), 1, "{keys}");
            assert_eq!(
                found(keys, "use winit::{keyboard::Key, window::Window};\n"),
                1
            );
            assert_eq!(found(keys, "use flux_renderer::Icon;\n"), 1);
        }
    }
}
