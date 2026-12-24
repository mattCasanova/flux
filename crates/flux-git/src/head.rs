use crate::constants::{
    BRANCHES, COMMIT_DIGITS, IS_ON, KEPT_ELSEWHERE, MOST_NAME_BYTES, SHORT_COMMIT,
};
use crate::error::Why;

// What `HEAD` says: the branch it is on, or the start of the commit's
// name where it is on none. None where git keeps that elsewhere. A name
// is bytes, as git holds it to no encoding; with a control character in
// it, it is none git would make.
pub(crate) fn branch_in(head: &[u8]) -> Result<Option<Vec<u8>>, Why> {
    let said = head.trim_ascii();
    let name = match said.strip_prefix(IS_ON) {
        Some(on) => {
            let on = on.trim_ascii_start();
            on.strip_prefix(BRANCHES).unwrap_or(on)
        }
        None => short_commit(said).ok_or(Why::NotGits)?,
    };
    if name == KEPT_ELSEWHERE {
        return Ok(None);
    }
    if name.is_empty() || name.iter().any(u8::is_ascii_control) {
        return Err(Why::NotGits);
    }
    if name.len() > MOST_NAME_BYTES {
        return Err(Why::NameTooLong);
    }
    Ok(Some(name.to_vec()))
}

// The branch it is on by its whole name, and none where it is on none.
pub(crate) fn on_branch(head: &[u8]) -> Option<&[u8]> {
    let on = head.trim_ascii().strip_prefix(IS_ON)?;
    on.trim_ascii_start().strip_prefix(BRANCHES)
}

fn short_commit(said: &[u8]) -> Option<&[u8]> {
    let is_a_commit = COMMIT_DIGITS.contains(&said.len()) && said.iter().all(u8::is_ascii_hexdigit);
    said.get(..SHORT_COMMIT).filter(|_| is_a_commit)
}
