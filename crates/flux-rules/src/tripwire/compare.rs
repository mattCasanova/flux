//! What counts as a loosening in the settings: `clippy.toml`, the
//! lint tables, and the rules' own numbers. Each function takes the
//! text before and the text now and gives back the loosenings as
//! the exact words `loosened.md` must name them by.

use std::collections::{BTreeMap, BTreeSet};

use crate::scan::{self, Squeezed};
use crate::toml;

/// The settings of `clippy.toml` that are limits: lower is stricter.
const LIMITS: [&str; 3] = [
    "too-many-lines-threshold",
    "cognitive-complexity-threshold",
    "too-many-arguments-threshold",
];

/// Whether `clippy.toml`'s `key` going from `was` to `now` can only
/// have made clippy stricter. Anything not known to is named.
fn stricter(key: &str, was: &str, now: &str) -> bool {
    if LIMITS.contains(&key) {
        let lower = was.parse::<u64>().ok().zip(now.parse::<u64>().ok());
        lower.is_some_and(|(was, now)| now <= was)
    } else if key.starts_with("disallowed-") {
        banned(now).is_superset(&banned(was))
    } else {
        key.starts_with("allow-") && now == "false"
    }
}

/// `clippy.toml`. Named: a key that is new (but a new `disallowed-*`
/// list), a key taken away (but an `allow-*-in-tests = true`), a
/// banned path taken off a list, and any value changed in a way not
/// known to be stricter. Known to be stricter: one of the three
/// limits going down, a ban list gaining entries, an `allow-*`
/// going to `false`.
pub(super) fn clippy(before: &str, after: &str) -> Vec<String> {
    let settings = |text: &str| -> BTreeMap<String, String> {
        toml::entries(text)
            .into_iter()
            .map(|entry| (entry.key, entry.value))
            .collect()
    };
    let (before, after) = (settings(before), settings(after));
    let mut found = Vec::new();
    for (key, was) in &before {
        let now = after.get(key).map_or("", String::as_str);
        let gone = !after.contains_key(key);
        let allowance_gone =
            gone && key.starts_with("allow-") && key.ends_with("-in-tests") && was == "true";
        if key.starts_with("disallowed-") {
            let kept = banned(now);
            let lost = banned(was).into_iter().filter(|path| !kept.contains(path));
            found.extend(lost.map(|path| format!("clippy.toml {key} {path} removed")));
        } else if gone && !allowance_gone {
            found.push(format!("clippy.toml {key} {was} -> removed"));
        } else if !gone && now != was && !stricter(key, was, now) {
            found.push(format!("clippy.toml {key} {was} -> {now}"));
        }
    }
    let new = after.iter().filter(|(key, _)| !before.contains_key(*key));
    let new = new.filter(|(key, now)| !key.starts_with("disallowed-") && !stricter(key, "", now));
    found.extend(new.map(|(key, now)| format!("clippy.toml {key} none -> {now}")));
    found
}

/// The paths a `disallowed-*` list bans: each entry is a string or
/// `{ path = "…", … }`.
fn banned(list: &str) -> BTreeSet<String> {
    let list = list.trim();
    let inner = list
        .strip_prefix('[')
        .and_then(|list| list.strip_suffix(']'));
    crate::attrs::args(inner.unwrap_or(""))
        .into_iter()
        .filter_map(|entry| {
            let entry = entry.trim();
            let named = match entry
                .strip_prefix('{')
                .and_then(|entry| entry.strip_suffix('}'))
            {
                Some(fields) => fields_of(fields).remove("path")?,
                None => entry.to_string(),
            };
            toml::strings(&named).into_iter().next()
        })
        .collect()
}

/// The fields of an inline table, `a = 1, b = "x"`, by name.
fn fields_of(table: &str) -> BTreeMap<String, String> {
    crate::attrs::args(table)
        .into_iter()
        .filter_map(|field| {
            let (key, value) = field.split_once('=')?;
            Some((key.trim().to_string(), value.trim().to_string()))
        })
        .collect()
}

/// A lint as the top manifest sets it.
#[derive(Debug, PartialEq, Eq)]
struct Lint {
    level: String,
    /// As written; "0" when it is not.
    priority: String,
}

/// The lints the top manifest sets, by `tool::name`. A lint is
/// `"warn"` or `{ level = "warn", priority = -1 }`, in either kind
/// of quotes.
fn lint_levels(manifest: &str) -> BTreeMap<String, Lint> {
    let unquoted = |value: &str| toml::strings(value).into_iter().next().unwrap_or_default();
    toml::entries(manifest)
        .into_iter()
        .filter_map(|entry| {
            let tool = entry.table.strip_prefix("workspace.lints.")?;
            let value = entry.value.trim();
            let table = value
                .strip_prefix('{')
                .and_then(|value| value.strip_suffix('}'));
            let lint = match table.map(fields_of) {
                Some(fields) => Lint {
                    level: unquoted(fields.get("level").map_or("", String::as_str)),
                    priority: fields
                        .get("priority")
                        .cloned()
                        .unwrap_or_else(|| "0".to_string()),
                },
                None => Lint {
                    level: unquoted(value),
                    priority: "0".to_string(),
                },
            };
            Some((format!("{tool}::{}", entry.key), lint))
        })
        .collect()
}

/// How strict a level is; one the rules do not know is the least.
fn strictness(level: &str) -> u8 {
    match level {
        "warn" => 1,
        "deny" => 2,
        "forbid" => 3,
        _ => 0,
    }
}

/// The lint tables of the top `Cargo.toml`: a lint that was on taken
/// away or turned down, a lint whose priority changed (which of two
/// settings wins), and any lint newly set to `allow`.
pub(super) fn lints(before: &str, after: &str) -> Vec<String> {
    let (before, after) = (lint_levels(before), lint_levels(after));
    let mut found = Vec::new();
    for (lint, was) in &before {
        let Some(now) = after.get(lint) else {
            if strictness(&was.level) > 0 {
                found.push(format!("lint {lint} {} -> removed", was.level));
            }
            continue;
        };
        if strictness(&now.level) < strictness(&was.level) {
            found.push(format!("lint {lint} {} -> {}", was.level, now.level));
        }
        if now.priority != was.priority {
            found.push(format!(
                "lint {lint} priority {} -> {}",
                was.priority, now.priority
            ));
        }
    }
    for (lint, now) in &after {
        if strictness(&now.level) == 0 && !before.contains_key(lint) {
            found.push(format!("lint {lint} none -> {}", now.level));
        }
    }
    found
}

/// The numbers `limits.rs` sets, by name, and what in it is not a
/// plain `pub(crate) const NAME: usize = N;` or is set twice.
/// Comments and strings are taken out first, so a number in a
/// comment is not read as a limit.
pub(super) fn limit_values(text: &str) -> (BTreeMap<String, u64>, Vec<String>) {
    let mut values = BTreeMap::new();
    let mut faults = Vec::new();
    for line in scan::code(text).lines() {
        let squeezed = Squeezed::of(line);
        let line = squeezed.text();
        if line.is_empty() {
            continue;
        }
        let parts = line
            .strip_prefix("pub(crate)const ")
            .and_then(|rest| rest.strip_suffix(';'))
            .and_then(|rest| rest.split_once(":usize="));
        let value = parts
            .and_then(|(name, value)| Some((name, value.replace('_', "").parse::<u64>().ok()?)));
        match value {
            None => faults.push(format!(
                "`{line}` is not `pub(crate) const NAME: usize = N;`"
            )),
            Some((name, _)) if values.contains_key(name) => {
                faults.push(format!("{name} is set twice"));
            }
            Some((name, value)) => {
                values.insert(name.to_string(), value);
            }
        }
    }
    (values, faults)
}

/// The numbers in `limits.rs`: one raised, or taken away.
pub(super) fn limits(before: &str, after: &str) -> Vec<String> {
    let (after, _) = limit_values(after);
    limit_values(before)
        .0
        .into_iter()
        .filter_map(|(name, was)| match after.get(&name) {
            None => Some(format!("limit {name} {was} -> removed")),
            Some(now) if *now > was => Some(format!("limit {name} {was} -> {now}")),
            Some(_) => None,
        })
        .collect()
}
