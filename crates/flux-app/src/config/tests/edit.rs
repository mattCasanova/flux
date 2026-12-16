//! Edits to the config file on disk.

use super::*;

/// Writing the theme's name changes that one value: comments,
/// spacing and every other key come through untouched.
/// A table the file does not have yet is added at its end, below
/// the comments that close the file: those belong to the table
/// above them (the list of keys under `[keys]`), and a line
/// uncommented there later must still be a key.
#[test]
fn a_new_table_goes_below_the_files_last_comments() {
    let dir = std::env::temp_dir().join(format!("flux-newtable-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    std::fs::write(
        &path,
        "[font]\nsize = 14.0\n\n[keys]\n# Every action:\n# new_tab = \"cmd+t\"\n",
    )
    .unwrap();
    set_values(
        &path,
        &[
            ("cursor", "style", toml_edit::Value::from("underline")),
            ("cursor", "blink", toml_edit::Value::from(true)),
        ],
    )
    .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let (keys, list, cursor) = (
        text.find("[keys]").unwrap(),
        text.find("# new_tab").unwrap(),
        text.find("[cursor]").unwrap(),
    );
    assert!(keys < list && list < cursor, "{text}");
    assert!(text.contains("style = \"underline\"") && text.contains("blink = true"));
    // Uncommented, the key is still under [keys].
    let edited = text.replace("# new_tab", "new_tab");
    let parsed: toml::Table = toml::from_str(&edited).unwrap();
    assert!(parsed["keys"].as_table().unwrap().contains_key("new_tab"));
    assert_eq!(parsed["cursor"].as_table().unwrap().len(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn setting_the_theme_name_leaves_the_rest_of_the_file_alone() {
    let dir = std::env::temp_dir().join(format!("flux-setname-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");

    // The shipped config: only the one line differs afterwards.
    std::fs::write(&path, DEFAULT_CONFIG_TOML).unwrap();
    set_theme_name(&path, "catppuccin-latte").unwrap();
    let after = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        after,
        DEFAULT_CONFIG_TOML.replacen(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\"",
            1
        )
    );
    assert!(!dir.join("config.toml.partial").exists());

    // An older config: a [theme] table with colors and no name,
    // and a comment on the line.
    let old = "# mine\n[font]\nsize = 14.0 # big\n\n[theme]\n# colors\nbackground = \"#101010\"\n\n[sidebar]\nwidth = 200\n";
    std::fs::write(&path, old).unwrap();
    set_theme_name(&path, "tokyo-night").unwrap();
    let after = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        after,
        "# mine\n[font]\nsize = 14.0 # big\n\n[theme]\n# colors\nbackground = \"#101010\"\nname = \"tokyo-night\"\n\n[sidebar]\nwidth = 200\n"
    );
    // Changing it again keeps a comment after the value.
    std::fs::write(&path, "[theme]\nname = \"a\" # the theme\n").unwrap();
    set_theme_name(&path, "b").unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[theme]\nname = \"b\" # the theme\n"
    );

    // No [theme] at all: one is added.
    std::fs::write(&path, "[font]\nsize = 14.0\n").unwrap();
    set_theme_name(&path, "tokyo-night").unwrap();
    let parsed: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
    assert_eq!(parsed["theme"]["name"].as_str(), Some("tokyo-night"));
    assert_eq!(parsed["font"]["size"].as_float(), Some(14.0));

    // A file that does not parse is left exactly as it was.
    std::fs::write(&path, "[theme\n").unwrap();
    assert!(set_theme_name(&path, "x").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "[theme\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A config that is a link into a dotfiles folder stays a link:
/// the file it points at is the one changed. Permissions and
/// Windows line endings come through, and a read-only file is
/// refused, not written over.
#[cfg(unix)]
#[test]
fn setting_the_theme_name_respects_links_permissions_and_line_endings() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("flux-setname-link-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(dir.join("dotfiles")).unwrap();
    let real = dir.join("dotfiles").join("flux.toml");
    let link = dir.join("config.toml");
    std::fs::write(&real, "[theme]\nname = \"a\"\n").unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();

    set_theme_name(&link, "b").unwrap();
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "still a link"
    );
    assert_eq!(
        std::fs::read_to_string(&real).unwrap(),
        "[theme]\nname = \"b\"\n"
    );
    let mode = std::fs::metadata(&real).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "permissions kept");
    let leftovers: Vec<_> = std::fs::read_dir(dir.join("dotfiles"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(leftovers.len(), 1, "no partial file left: {leftovers:?}");

    // Windows line endings and a byte-order mark are kept.
    std::fs::write(
        &real,
        "\u{feff}[font]\r\nsize = 14.0\r\n\r\n[theme]\r\nname = \"a\"\r\n",
    )
    .unwrap();
    set_theme_name(&link, "b").unwrap();
    assert_eq!(
        std::fs::read_to_string(&real).unwrap(),
        "\u{feff}[font]\r\nsize = 14.0\r\n\r\n[theme]\r\nname = \"b\"\r\n"
    );

    // Read-only: refused, and left as it was.
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o444)).unwrap();
    let error = format!("{:#}", set_theme_name(&link, "c").unwrap_err());
    assert!(error.contains("is read-only"), "{error}");
    assert!(
        std::fs::read_to_string(&real)
            .unwrap()
            .contains("name = \"b\"")
    );
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
