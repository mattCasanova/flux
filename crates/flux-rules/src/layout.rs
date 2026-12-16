//! Where things are: every Rust file in a crate and declared by it,
//! every crate a member that takes the workspace's lints whole.
//!
//! The rules and the lints look at the workspace's members. Rust
//! anywhere else, a manifest of its own beside them, or a file no
//! `mod` names would be code nothing checks.

use crate::modules::is_root;
use crate::source::Tree;
use crate::toml;

/// Why a `.rs` file may not be where it is, if it may not.
fn misplaced(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split('/').collect();
    let in_place = match parts.as_slice() {
        ["crates", member, "build.rs"]
        | ["crates", member, "src" | "tests" | "examples", _, ..] => member.starts_with("flux-"),
        _ => false,
    };
    (!in_place)
        .then(|| format!("{name}: Rust lives in crates/flux-*/ (src, tests, examples or build.rs)"))
}

/// All of Flux's Rust is in the workspace's crates, in the folders
/// cargo builds from. The whole repository is searched.
#[test]
fn there_is_no_rust_outside_the_crates() {
    let stray: Vec<String> = Tree::here()
        .files
        .iter()
        .filter_map(|file| misplaced(&file.name))
        .collect();
    assert!(stray.is_empty(), "\n{}", stray.join("\n"));
}

/// Why a `Cargo.toml` may not be where it is, if it may not.
fn stray_manifest(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split('/').collect();
    let in_place = match parts.as_slice() {
        ["Cargo.toml"] => true,
        ["crates", member, "Cargo.toml"] => member.starts_with("flux-"),
        _ => false,
    };
    (!in_place).then(|| format!("{name}: a manifest is the top one or crates/flux-*/Cargo.toml"))
}

/// The workspace's members are `crates/flux-*`. A manifest anywhere
/// else would be a package the gate does not build or lint.
#[test]
fn every_manifest_is_a_workspace_member() {
    let manifests = &Tree::here().manifests;
    assert!(
        manifests.len() > 5,
        "found only {} manifests",
        manifests.len()
    );
    let stray: Vec<String> = manifests
        .iter()
        .filter_map(|(name, _)| stray_manifest(name))
        .collect();
    assert!(stray.is_empty(), "\n{}", stray.join("\n"));
}

/// What is wrong with how a member's manifest takes the workspace's
/// lints, if anything is. `[lints]` with `workspace = true` and the
/// one-line `lints.workspace = true` say the same and both pass.
fn lints_fault(manifest: &str) -> Option<&'static str> {
    let entries = toml::entries(manifest);
    let lints: Vec<(String, &str)> = entries
        .iter()
        .filter_map(|entry| {
            let key = match entry.table.as_str() {
                "lints" => entry.key.clone(),
                "" => entry.key.strip_prefix("lints.")?.trim().to_string(),
                table => format!("{}.{}", table.strip_prefix("lints.")?, entry.key),
            };
            Some((key, entry.value.as_str()))
        })
        .collect();
    let taken = |(key, value): &(String, &str)| key == "workspace" && *value == "true";
    if lints.is_empty() {
        Some("has no `[lints]` with `workspace = true`, so no lint is on for it")
    } else if lints.iter().all(taken) && lints.len() == 1 {
        None
    } else if lints.iter().any(|(key, _)| key.contains('.')) {
        Some("sets lints of its own: only `[lints]` with `workspace = true` is allowed")
    } else {
        Some("`[lints]` may hold `workspace = true` and nothing else")
    }
}

/// A crate that leaves `[lints] workspace = true` out is checked by
/// no lint at all, and one that adds a key could lower a lint for
/// itself.
#[test]
fn every_member_takes_the_workspace_lints_whole() {
    let faults: Vec<String> = Tree::here()
        .manifests
        .iter()
        .filter(|(name, _)| name != "Cargo.toml")
        .filter_map(|(name, text)| Some(format!("{name} {}", lints_fault(text)?)))
        .collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// A file nothing declares is not compiled, so it is not linted or
/// tested either: dead code that looks alive. And a module switched
/// by a feature or a made-up flag is a file some build leaves out,
/// perhaps every build the gate makes: a module is switched only by
/// `test` or by the target.
#[test]
fn every_file_is_declared() {
    let files = &Tree::here().files;
    let lost = files.iter().filter(|file| !file.declared).map(|file| {
        format!(
            "{}: no `mod` line declares it and cargo does not build it",
            file.name
        )
    });
    let switched = files
        .iter()
        .flat_map(|file| file.mod_faults.iter().cloned());
    let faults: Vec<String> = lost.chain(switched).collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// Why a file that steers a tool may not be where it is, if it may
/// not.
fn other_config(name: &str) -> Option<String> {
    let file = crate::source::file_name(name);
    let in_cargo_folder = name.split('/').rev().nth(1) == Some(".cargo");
    if matches!(file, "clippy.toml" | ".clippy.toml") && name != "clippy.toml" {
        Some(format!(
            "{name}: clippy is set up in the top clippy.toml and nowhere else"
        ))
    } else if in_cargo_folder && matches!(file, "config" | "config.toml") {
        Some(format!(
            "{name}: a cargo config can pass flags that turn lints off; Flux has none"
        ))
    } else {
        None
    }
}

/// What in the top manifest takes a crate out of the workspace.
fn excluded(manifest: &str) -> Option<String> {
    let entries = toml::entries(manifest);
    let exclude = toml::table(&entries, "workspace")
        .into_iter()
        .find(|entry| entry.key == "exclude")?;
    Some(format!(
        "Cargo.toml: `[workspace] exclude = {}`: a crate left out of the workspace is not linted or tested",
        exclude.value
    ))
}

/// The lints are set in two places, the top `Cargo.toml` and the top
/// `clippy.toml`. A second clippy file in a folder, a `.cargo`
/// config with flags, or a crate excluded from the workspace would
/// each loosen them with every other rule still passing.
#[test]
fn nothing_else_steers_the_lints() {
    let tree = Tree::here();
    let top = tree.manifests.iter().find(|(name, _)| name == "Cargo.toml");
    let (_, manifest) = top.expect("the top manifest is read");
    let faults: Vec<String> = tree
        .names
        .iter()
        .filter_map(|name| other_config(name))
        .chain(excluded(manifest))
        .collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_is_only_in_a_members_own_folders() {
        assert_eq!(misplaced("crates/flux-app/src/app/a.rs"), None);
        assert_eq!(misplaced("crates/flux-app/build.rs"), None);
        assert_eq!(misplaced("crates/flux-app/tests/a.rs"), None);
        assert_eq!(misplaced("crates/flux-app/examples/a.rs"), None);
        for stray in [
            "build.rs",
            "scripts/tool.rs",
            "src/main.rs",
            "resources/x/y.rs",
            "crates/stray.rs",
            "crates/flux-app/stray.rs",
            "crates/flux-app/benches/a.rs",
            "crates/other/src/lib.rs",
        ] {
            assert!(misplaced(stray).is_some(), "{stray}");
        }
    }

    #[test]
    fn a_manifest_is_the_top_one_or_a_members() {
        assert_eq!(stray_manifest("Cargo.toml"), None);
        assert_eq!(stray_manifest("crates/flux-app/Cargo.toml"), None);
        for stray in [
            "tools/Cargo.toml",
            "crates/other/Cargo.toml",
            "crates/flux-app/inner/Cargo.toml",
            "crates/Cargo.toml",
        ] {
            assert!(stray_manifest(stray).is_some(), "{stray}");
        }
    }

    #[test]
    fn a_member_takes_the_workspace_lints_and_changes_none() {
        let fault = |text: &str| lints_fault(text).unwrap_or("");
        assert_eq!(
            lints_fault("[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n"),
            None
        );
        assert_eq!(
            lints_fault("lints.workspace = true\n\n[package]\nname = \"a\"\n"),
            None
        );
        assert!(fault("[package]\nname = \"a\"\n").contains("has no `[lints]`"));
        assert!(fault("[lints]\nworkspace = false\n").contains("nothing else"));
        assert!(fault("[lints]\nworkspace = true\nrust = {}\n").contains("nothing else"));
        assert!(fault("lints.workspace = false\n").contains("nothing else"));
        assert!(
            fault("[lints]\nworkspace = true\n[lints.clippy]\nunwrap_used = \"allow\"\n")
                .contains("of its own")
        );
        assert!(fault("[lints.rust]\nunsafe_code = \"allow\"\n").contains("of its own"));
        assert!(
            fault("lints.workspace = true\nlints.clippy.unwrap_used = \"allow\"\n")
                .contains("of its own")
        );
        // A `[lints]` that is only words in a long string is none.
        assert!(
            fault("description = \"\"\"\n[lints]\nworkspace = true\n\"\"\"\n")
                .contains("has no `[lints]`")
        );
    }

    #[test]
    fn a_second_clippy_file_or_a_cargo_config_is_refused() {
        assert_eq!(other_config("clippy.toml"), None);
        assert_eq!(other_config("crates/flux-app/Cargo.toml"), None);
        for bad in [
            ".clippy.toml",
            "crates/flux-app/clippy.toml",
            "crates/flux-app/src/.clippy.toml",
            ".cargo/config.toml",
            ".cargo/config",
            "crates/flux-app/.cargo/config.toml",
        ] {
            assert!(other_config(bad).is_some(), "{bad}");
        }
    }

    #[test]
    fn a_crate_excluded_from_the_workspace_is_refused() {
        assert_eq!(
            excluded("[workspace]\nmembers = [\"crates/flux-*\"]\n"),
            None
        );
        let fault =
            excluded("[workspace]\nmembers = [\"crates/flux-*\"]\nexclude = [\"crates/flux-x\"]\n")
                .unwrap();
        assert!(fault.contains("exclude = [\"crates/flux-x\"]"), "{fault}");
        assert_eq!(excluded("[package]\nexclude = [\"a\"]\n"), None);
    }

    #[test]
    fn a_root_needs_no_declaration() {
        assert!(is_root("crates/flux-app/src/main.rs"));
        assert!(!is_root("crates/flux-app/src/app.rs"));
    }
}
