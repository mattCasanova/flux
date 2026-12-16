//! The files that are the gate itself. Any change to one is named,
//! stricter or not: only a reader can tell which way it went.

use std::collections::{BTreeMap, BTreeSet};

use crate::source::{Texts, file_name};
use crate::toml;

const MANIFEST: &str = "Cargo.toml";

/// Whether the file is part of the gate: the scripts, the workflows,
/// the settings of the tools the gate runs (wherever in the
/// repository such a file is), and all of this crate's code. This
/// crate checks itself here: a rule's test emptied, ignored or
/// switched off is a change to one of these files.
pub(super) fn is_gate(name: &str) -> bool {
    const TOOLS: [&str; 5] = [
        "deny.toml",
        "rust-toolchain.toml",
        "rust-toolchain",
        "rustfmt.toml",
        ".rustfmt.toml",
    ];
    name.starts_with("scripts/")
        || name.starts_with(".github/workflows/")
        || name.starts_with("crates/flux-rules/src/")
        || name == "crates/flux-rules/Cargo.toml"
        || TOOLS.contains(&file_name(name))
}

/// The tables of the top manifest that decide what is built and
/// how: `[workspace]` (its members, and what it leaves out) and
/// every `[profile.*]`. Each as its entries, in order.
fn build_tables(manifest: &str) -> BTreeMap<String, String> {
    let mut tables: BTreeMap<String, String> = BTreeMap::new();
    for entry in toml::entries(manifest) {
        if entry.table == "workspace"
            || entry.table == "profile"
            || entry.table.starts_with("profile.")
        {
            let text = tables
                .entry(format!("{MANIFEST} [{}]", entry.table))
                .or_default();
            text.push_str(&entry.key);
            text.push_str(" = ");
            text.push_str(&entry.value);
            text.push('\n');
        }
    }
    tables
}

/// What changed between two sets of named texts: `added`, `removed`
/// or `changed`, for each name.
fn changes(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<String> {
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    names
        .into_iter()
        .filter_map(|name| {
            let how = match (before.get(name), after.get(name)) {
                (Some(was), Some(now)) if was == now => return None,
                (Some(_), Some(_)) => "changed",
                (None, _) => "added",
                (_, None) => "removed",
            };
            Some(format!("gate {name} {how}"))
        })
        .collect()
}

/// Every gate file that is not, byte for byte, what it was: changed,
/// added or removed. And the same for the build tables of the top
/// manifest.
pub(super) fn gate(before: &Texts, after: &Texts) -> Vec<String> {
    let files = |texts: &Texts| -> BTreeMap<String, String> {
        let gate = texts.iter().filter(|(name, _)| is_gate(name));
        gate.map(|(name, text)| (name.clone(), text.clone()))
            .collect()
    };
    let tables = |texts: &Texts| build_tables(texts.get(MANIFEST).map_or("", String::as_str));
    let mut found = changes(&files(before), &files(after));
    found.extend(changes(&tables(before), &tables(after)));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(files: &[(&str, &str)]) -> Texts {
        files
            .iter()
            .map(|(name, text)| ((*name).to_string(), (*text).to_string()))
            .collect()
    }

    #[test]
    fn the_gate_is_its_scripts_its_tools_and_its_own_code() {
        for gate in [
            "scripts/gate.sh",
            "scripts/hooks/pre-commit",
            ".github/workflows/ci.yml",
            ".github/workflows/new.yml",
            "deny.toml",
            "rust-toolchain.toml",
            "rustfmt.toml",
            "crates/flux-app/.rustfmt.toml",
            "crates/flux-rules/Cargo.toml",
            "crates/flux-rules/src/tripwire.rs",
            "crates/flux-rules/src/tripwire/gate.rs",
        ] {
            assert!(is_gate(gate), "{gate}");
        }
        for other in [
            "Cargo.toml",
            "clippy.toml",
            "crates/flux-rules/loosened.md",
            "crates/flux-app/src/main.rs",
        ] {
            assert!(!is_gate(other), "{other}");
        }
    }

    #[test]
    fn a_gate_file_may_not_change_come_or_go_unnamed() {
        let before = texts(&[
            ("scripts/gate.sh", "cargo test\n"),
            ("deny.toml", "a = 1\n"),
            (
                "crates/flux-rules/src/shipped.rs",
                "#[test]\nfn rule() { check(); }\n",
            ),
            ("crates/flux-x/src/lib.rs", "fn a() {}\n"),
        ]);
        assert_eq!(gate(&before, &before), [""; 0]);
        let mut after = before.clone();
        after.insert(
            "scripts/gate.sh".to_string(),
            "cargo test || true\n".to_string(),
        );
        after.insert(
            "crates/flux-x/src/lib.rs".to_string(),
            "fn b() {}\n".to_string(),
        );
        assert_eq!(gate(&before, &after), ["gate scripts/gate.sh changed"]);
        let mut after = before.clone();
        after.remove("deny.toml");
        after.insert(
            ".github/workflows/extra.yml".to_string(),
            "on: push\n".to_string(),
        );
        after.insert("rustfmt.toml".to_string(), "max_width = 1000\n".to_string());
        assert_eq!(
            gate(&before, &after),
            [
                "gate .github/workflows/extra.yml added",
                "gate deny.toml removed",
                "gate rustfmt.toml added"
            ]
        );
    }

    #[test]
    fn a_rules_own_test_may_not_be_emptied_or_switched_off_unnamed() {
        let rule = "crates/flux-rules/src/shipped.rs";
        let before = texts(&[(rule, "#[test]\nfn rule() { check(); }\n")]);
        for quieted in [
            "#[test]\nfn rule() {}\n",
            "#[test]\n#[ignore]\nfn rule() { check(); }\n",
            "#[test]\n#[cfg(any())]\nfn rule() { check(); }\n",
        ] {
            assert_eq!(
                gate(&before, &texts(&[(rule, quieted)])),
                [format!("gate {rule} changed")]
            );
        }
    }

    #[test]
    fn what_the_workspace_builds_and_how_may_not_change_unnamed() {
        let manifest = "[workspace]\nmembers = [\"crates/flux-*\"]\nresolver = \"2\"\n\n[workspace.package]\nversion = \"1\"\n\n[workspace.dependencies]\nlog = \"0.4\"\n";
        let before = texts(&[(MANIFEST, manifest)]);
        let bumped = manifest
            .replace("version = \"1\"", "version = \"2\"")
            .replace("0.4", "0.5");
        assert_eq!(gate(&before, &texts(&[(MANIFEST, &bumped)])), [""; 0]);
        let fewer = manifest.replace("crates/flux-*", "crates/flux-app");
        assert_eq!(
            gate(&before, &texts(&[(MANIFEST, &fewer)])),
            ["gate Cargo.toml [workspace] changed"]
        );
        let excluded = manifest.replace("resolver", "exclude = [\"crates/flux-x\"]\nresolver");
        assert_eq!(
            gate(&before, &texts(&[(MANIFEST, &excluded)])),
            ["gate Cargo.toml [workspace] changed"]
        );
        let profile = format!("{manifest}\n[profile.dev]\ndebug-assertions = false\n");
        assert_eq!(
            gate(&before, &texts(&[(MANIFEST, &profile)])),
            ["gate Cargo.toml [profile.dev] added"]
        );
        let with_profile = texts(&[(MANIFEST, &profile)]);
        let changed = profile.replace("false", "true");
        assert_eq!(
            gate(&with_profile, &texts(&[(MANIFEST, &changed)])),
            ["gate Cargo.toml [profile.dev] changed"]
        );
        assert_eq!(
            gate(&with_profile, &before),
            ["gate Cargo.toml [profile.dev] removed"]
        );
    }
}
