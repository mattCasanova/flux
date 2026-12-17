//! The filter drivers a repository's own config names, as `git config
//! --show-scope --name-only -z --get-regexp '^filter\.'` prints them:
//! a scope and a key, each ending with NUL.
//!
//! A driver named only in the user's config or the system's is left
//! out: it runs for the user's own `git status` too.

use std::collections::BTreeSet;

use super::records::{self, End, Unread};

const WHAT: &str = "git config";

/// The names of the filter drivers set by config other than the
/// user's and the system's, each once, in byte order.
///
/// # Errors
///
/// A scope with no key after it, or a key that is not
/// `filter.<name>.<key>`.
pub fn parse(bytes: &[u8], end: End) -> Result<Vec<Vec<u8>>, Unread> {
    let fields = records::split(bytes, 0, end, WHAT)?;
    let mut names = BTreeSet::new();
    for (at, pair) in fields.chunks(2).enumerate() {
        let unread = |why| Unread::new(WHAT, at + 1, pair.concat().as_slice(), why);
        let [scope, key] = pair else {
            return Err(unread("a scope with no key after it"));
        };
        if matches!(*scope, b"system" | b"global") {
            continue;
        }
        // `filter.<name>.<key>`: the name is all between the first
        // dot and the last, and may hold dots.
        let name = key
            .strip_prefix(b"filter.")
            .and_then(|rest| {
                rest.iter()
                    .rposition(|b| *b == b'.')
                    .map(|dot| rest.split_at(dot).0)
            })
            .filter(|name| !name.is_empty())
            .ok_or_else(|| unread("a key that is not `filter.<name>.<key>`"))?;
        names.insert(name.to_vec());
    }
    Ok(names.into_iter().collect())
}
