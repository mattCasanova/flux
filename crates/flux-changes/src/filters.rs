use std::collections::BTreeSet;

use crate::constants::{FILTER, OWN_SCOPES};
use crate::error::{Unread, What, Why};
use crate::records::{self, End};

// The filter drivers a repository's own config names, as `git config
// --show-scope --name-only -z --get-regexp '^filter\.'` prints them: a
// scope and a key, each ending with NUL. Each name once, in byte order.
//
// One named only in the person's config or the system's is left out: it
// runs for their own `git status` too.
pub fn filters(bytes: &[u8], end: End) -> Result<Vec<Vec<u8>>, Unread> {
    let fields = records::split(bytes, end, What::Config)?;
    let mut names = BTreeSet::new();
    for (at, pair) in fields.chunks(2).enumerate() {
        let unread = What::Config.unread(at + 1);
        let [(_, scope), (_, key)] = pair else {
            return Err(unread(Why::ScopeAlone));
        };
        if OWN_SCOPES.contains(scope) {
            continue;
        }
        names.insert(name_in(key).ok_or_else(|| unread(Why::NotAFilter))?);
    }
    Ok(names.into_iter().collect())
}

// `filter.<name>.<key>`: the name is all between the first dot and the
// last, and may hold dots.
fn name_in(key: &[u8]) -> Option<Vec<u8>> {
    let rest = key.strip_prefix(FILTER)?;
    let last_dot = rest.iter().rposition(|byte| *byte == b'.')?;
    let (name, _) = rest.split_at(last_dot);
    (!name.is_empty()).then(|| name.to_vec())
}
