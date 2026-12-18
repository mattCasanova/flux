//! Which crate may depend on which, asked of cargo itself.
//!
//! `cargo tree` prints what a package is built from; these rules
//! read its lines. Every edge is counted for every target (macOS,
//! Linux, Windows), so an edge behind `cfg(target_os = …)` counts.
//! See `docs/architecture-rules.md`, rules 1 and 2.

use std::process::Command;

use crate::source::{self, Tree};

/// What each Flux crate may depend on among the Flux crates: in the
/// code it ships and its build script (`ships`), and in its tests
/// besides (`tests`). The model is at the bottom, the window on top.
struct Edges {
    package: &'static str,
    ships: &'static [&'static str],
    tests: &'static [&'static str],
}

const ALLOWED: [Edges; 16] = [
    Edges {
        package: "flux-types",
        ships: &[],
        tests: &["flux-testlog"],
    },
    Edges {
        package: "flux-shell",
        ships: &[],
        tests: &["flux-testlog"],
    },
    Edges {
        package: "flux-input",
        // For how many cells wide a character is: the editor keeps
        // the cursor's cell when it moves up or down a line.
        ships: &["flux-types"],
        tests: &["flux-testlog"],
    },
    Edges {
        package: "flux-terminal",
        ships: &["flux-types"],
        // The end-to-end test runs a real zsh with Flux's script.
        tests: &["flux-shell", "flux-testlog"],
    },
    Edges {
        package: "flux-mux",
        ships: &["flux-types", "flux-terminal", "flux-input"],
        // The check of the tab groups logs what fails; a test reads it.
        tests: &["flux-testlog"],
    },
    // What git says changed, read into values: the parsers alone,
    // beneath nothing of Flux's.
    Edges {
        package: "flux-changes",
        ships: &[],
        tests: &[],
    },
    // Work off the main thread: the pool, the cancel, the stopwatch.
    // Beneath nothing of Flux's.
    Edges {
        package: "flux-work",
        ships: &[],
        tests: &[],
    },
    // Everything that asks git, off the main thread: the parsers and
    // the pool beneath it.
    Edges {
        package: "flux-git",
        ships: &["flux-changes", "flux-work"],
        tests: &["flux-testlog"],
    },
    // Colors, each theme a file of its own. The shared way one value
    // of a TOML file is changed lives here: the config crate calls
    // it, and a writer in the config crate would make a cycle.
    Edges {
        package: "flux-theme",
        ships: &["flux-types"],
        tests: &["flux-testlog"],
    },
    // The config file: its sections, the numbers Flux can draw with,
    // and writing one value back. Themes stay in flux-theme.
    Edges {
        package: "flux-config",
        ships: &["flux-shell", "flux-theme", "flux-types"],
        tests: &["flux-testlog"],
    },
    // The changes column: each changed file as a card, and the rows
    // on screen. The view types live in flux-types, so the renderer
    // draws them without this crate.
    Edges {
        package: "flux-cards",
        ships: &["flux-changes", "flux-git", "flux-types"],
        tests: &["flux-testlog"],
    },
    // Chords, the actions they run, and the bytes a key sends. A test
    // calls this with no window. The bytes stay outside the action
    // table. Prompt editing stays in the app.
    Edges {
        package: "flux-keys",
        ships: &["flux-types"],
        tests: &["flux-testlog"],
    },
    Edges {
        package: "flux-renderer",
        ships: &["flux-types"],
        tests: &[],
    },
    Edges {
        package: "flux-app",
        ships: &[
            "flux-types",
            "flux-shell",
            "flux-input",
            "flux-terminal",
            "flux-mux",
            "flux-changes",
            "flux-work",
            "flux-git",
            "flux-theme",
            "flux-config",
            "flux-cards",
            "flux-keys",
            "flux-renderer",
        ],
        tests: &["flux-testlog"],
    },
    // For tests only: it reads what the code under test logged. One
    // copy for the crates whose tests read the log, where each had
    // its own. In no `ships` list, so no crate can ship it.
    Edges {
        package: "flux-testlog",
        ships: &[],
        tests: &[],
    },
    // The rules depend on nothing at all, Flux's or anyone's.
    Edges {
        package: "flux-rules",
        ships: &[],
        tests: &[],
    },
];

/// The crates under the model: they build with no window, no GPU
/// and no clipboard anywhere beneath them.
const MODEL: [&str; 12] = [
    "flux-types",
    "flux-shell",
    "flux-input",
    "flux-terminal",
    "flux-mux",
    "flux-changes",
    "flux-work",
    "flux-git",
    "flux-theme",
    "flux-config",
    "flux-cards",
    "flux-keys",
];

/// What may not be beneath a model crate, direct or not: any
/// package whose name starts with one of these.
const GUI: [&str; 13] = [
    "winit",
    "wgpu",
    "naga",
    "cosmic-text",
    "arboard",
    "muda",
    "softbuffer",
    "raw-window-handle",
    "objc2-app-kit",
    "objc2-metal",
    "accesskit",
    "flux-renderer",
    "flux-app",
];

/// The names of the packages in what `cargo tree --prefix none`
/// printed, but for the first (the package asked about). A line is
/// `name v1.2.3`, with more after it; a `[build-dependencies]`
/// heading is not a package.
fn packages(printed: &str) -> Vec<String> {
    let mut names: Vec<String> = printed
        .lines()
        .skip(1)
        .filter(|line| !line.starts_with('['))
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_string)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Ask cargo what `package` is built from. `kinds` is which edges to
/// follow (`normal,build`, or `normal,build,dev` for tests too);
/// `direct` stops after the first step. Every feature is turned on,
/// so a dependency that is optional counts. Panics, saying why,
/// when cargo cannot answer: the rule never passes for want of an
/// answer.
fn tree(package: &str, kinds: &str, direct: bool) -> Vec<String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let mut command = Command::new(cargo);
    command
        .current_dir(source::root())
        .args(["tree", "--locked", "--all-features"])
        .args(["--target", "all", "--prefix", "none"])
        .args(["-p", package, "-e", kinds]);
    if direct {
        command.args(["--depth", "1"]);
    }
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("cargo tree did not run: {e}"));
    assert!(
        out.status.success(),
        "cargo tree -p {package} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let printed = String::from_utf8_lossy(&out.stdout);
    assert!(
        printed.starts_with(package),
        "cargo tree -p {package} printed something else:\n{printed}"
    );
    packages(&printed)
}

/// The edges of one crate that the table does not allow. `ships`
/// and `all` are what it depends on directly: in shipped code and
/// build script, and with its tests counted.
fn edge_faults(allowed: &Edges, ships: &[String], all: &[String]) -> Vec<String> {
    let package = allowed.package;
    let is_ours = |name: &&String| name.starts_with("flux-") || package == "flux-rules";
    let shipped = ships
        .iter()
        .filter(is_ours)
        .filter(|name| !allowed.ships.contains(&name.as_str()))
        .map(|name| format!("{package} depends on {name}"));
    let tested = all
        .iter()
        .filter(is_ours)
        .filter(|name| !ships.contains(name))
        .filter(|name| !allowed.tests.contains(&name.as_str()))
        .map(|name| format!("{package} depends on {name} in its tests"));
    shipped.chain(tested).collect()
}

/// The workspace's members that the table says nothing of, and the
/// table's rows that are no member.
fn table_faults(members: &[String]) -> Vec<String> {
    let unknown = members
        .iter()
        .filter(|member| !ALLOWED.iter().any(|row| row.package == *member))
        .map(|member| format!("{member} is not in the table of allowed edges"));
    let gone = ALLOWED
        .iter()
        .filter(|row| !members.iter().any(|member| member == row.package))
        .map(|row| format!("{} is in the table but is no crate", row.package));
    unknown.chain(gone).collect()
}

fn members() -> Vec<String> {
    let manifests = Tree::here().manifests.iter();
    manifests
        .filter_map(|(name, _)| name.strip_prefix("crates/")?.strip_suffix("/Cargo.toml"))
        .map(str::to_string)
        .collect()
}

/// Rule 1. A Flux crate depends on another only along an edge in
/// the table above. A crate that is not in the table fails.
#[test]
fn a_crate_depends_only_on_the_crates_it_may() {
    let mut faults = table_faults(&members());
    for allowed in &ALLOWED {
        let ships = tree(allowed.package, "normal,build", true);
        let all = tree(allowed.package, "normal,build,dev", true);
        faults.extend(edge_faults(allowed, &ships, &all));
    }
    assert!(
        faults.is_empty(),
        "an edge between crates that the table in edges.rs does not allow:\n{}",
        faults.join("\n")
    );
}

/// The window and GPU packages among what a model crate is built
/// from: any whose name starts with a banned one (`wgpu-core`,
/// `winit-types`, `objc2-app-kit`).
fn gui_faults(package: &str, beneath: &[String]) -> Vec<String> {
    let is_gui = |name: &&String| GUI.iter().any(|gui| name.starts_with(gui));
    beneath
        .iter()
        .filter(is_gui)
        .map(|name| format!("{package} has {name} beneath it"))
        .collect()
}

/// Rule 2. Nothing a model crate is built from, direct or not, in
/// shipped code, build script or tests, is a window, GPU or
/// clipboard package, or Flux's own renderer or app.
#[test]
fn no_gui_is_beneath_the_model() {
    let faults: Vec<String> = MODEL
        .iter()
        .flat_map(|package| {
            let beneath = tree(package, "normal,build,dev", false);
            // Fewer than this, and cargo said less than it should.
            // The smallest crates have only a few packages beneath
            // them (`flux-changes` and `flux-work` have `log` alone).
            let least = match *package {
                "flux-types" | "flux-changes" | "flux-work" => 1,
                // `flux-changes`, `flux-work`, `flux-testlog`, `log`.
                "flux-git" => 4,
                // `flux-types`, `bitflags`, `log`, `unicode-width`,
                // `flux-testlog`.
                "flux-keys" => 5,
                _ => 6,
            };
            assert!(
                beneath.len() >= least,
                "cargo tree -p {package} named only {} packages",
                beneath.len()
            );
            gui_faults(package, &beneath)
        })
        .collect();
    assert!(
        faults.is_empty(),
        "the model must build with no window or GPU package beneath it:\n{}",
        faults.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    #[test]
    fn the_lines_cargo_prints_are_read_as_package_names() {
        let printed = "flux-mux v0.4.1 (/x/crates/flux-mux)\n\
                       flux-types v0.4.1 (/x/crates/flux-types)\n\
                       log v0.4.29\n\
                       [build-dependencies]\n\
                       cc v1.2.0\n\
                       log v0.4.29 (*)\n";
        assert_eq!(packages(printed), ["cc", "flux-types", "log"]);
    }

    #[test]
    fn an_edge_the_table_does_not_allow_is_found() {
        let mux = ALLOWED
            .iter()
            .find(|row| row.package == "flux-mux")
            .unwrap();
        let fine = names(&["flux-types", "flux-terminal", "flux-input", "log"]);
        assert_eq!(edge_faults(mux, &fine, &fine), [""; 0]);
        let ships = names(&["flux-types", "flux-renderer", "log"]);
        let all = names(&["flux-types", "flux-renderer", "flux-shell", "log"]);
        assert_eq!(
            edge_faults(mux, &ships, &all),
            [
                "flux-mux depends on flux-renderer",
                "flux-mux depends on flux-shell in its tests"
            ]
        );
    }

    #[test]
    fn the_terminal_may_use_the_shell_in_its_tests_only() {
        let terminal = ALLOWED
            .iter()
            .find(|row| row.package == "flux-terminal")
            .unwrap();
        let ships = names(&["flux-types"]);
        let all = names(&["flux-types", "flux-shell"]);
        assert_eq!(edge_faults(terminal, &ships, &all), [""; 0]);
        assert_eq!(
            edge_faults(terminal, &all, &all),
            ["flux-terminal depends on flux-shell"]
        );
    }

    #[test]
    fn the_rules_may_depend_on_nothing() {
        let rules = ALLOWED
            .iter()
            .find(|row| row.package == "flux-rules")
            .unwrap();
        assert_eq!(edge_faults(rules, &[], &[]), [""; 0]);
        assert_eq!(
            edge_faults(rules, &names(&["syn"]), &names(&["syn"])),
            ["flux-rules depends on syn"]
        );
        assert_eq!(
            edge_faults(rules, &[], &names(&["regex"])),
            ["flux-rules depends on regex in its tests"]
        );
    }

    #[test]
    fn a_crate_the_table_does_not_know_is_found() {
        let mut members: Vec<String> = ALLOWED.iter().map(|row| row.package.to_string()).collect();
        assert_eq!(table_faults(&members), [""; 0]);
        members.push("flux-new".to_string());
        assert_eq!(
            table_faults(&members),
            ["flux-new is not in the table of allowed edges"]
        );
        assert_eq!(
            table_faults(&names(&["flux-types"])).len(),
            ALLOWED.len() - 1
        );
    }

    #[test]
    fn a_gui_package_beneath_the_model_is_found() {
        let beneath = names(&[
            "log",
            "winit",
            "wgpu-core",
            "naga",
            "raw-window-handle",
            "objc2-app-kit",
            "objc2-foundation",
            "flux-types",
        ]);
        assert_eq!(
            gui_faults("flux-mux", &beneath),
            [
                "flux-mux has winit beneath it",
                "flux-mux has wgpu-core beneath it",
                "flux-mux has naga beneath it",
                "flux-mux has raw-window-handle beneath it",
                "flux-mux has objc2-app-kit beneath it"
            ]
        );
    }
}
