use crate::constants::{HIDDEN_LAST, META, TURNED};
use crate::entry::Entry;
use crate::lines::{Begins, timed, whole};
use crate::shells_file::OfShell;

// With `EXTENDED_HISTORY` a line is `: <when>:<seconds it took>;<command>`,
// and without it the command alone. One of several lines has a backslash at
// the end of each but its last.
#[must_use]
pub fn of_zsh(bytes: &[u8], begins: Begins) -> OfShell {
    let (bytes, is_damaged) = unhidden(bytes);
    let mut entries = Vec::new();
    let mut command: Vec<u8> = Vec::new();
    // One whose last line is not there is still being written.
    for line in whole(&bytes, begins, goes_on) {
        command.extend(line);
        if goes_on(line) {
            command.pop();
            command.push(b'\n');
            continue;
        }
        let whole_command = std::mem::take(&mut command);
        entries.extend(match timed(&whole_command) {
            Some((at, ran)) => Entry::of(ran.to_vec(), Some(at)),
            None => Entry::of(whole_command, None),
        });
    }
    OfShell {
        entries,
        is_damaged,
    }
}

fn goes_on(line: &[u8]) -> bool {
    line.ends_with(b"\\")
}

fn unhidden(bytes: &[u8]) -> (Vec<u8>, bool) {
    let hidden = |marked: u8| {
        let byte = marked ^ TURNED;
        (byte == 0 || (META..=HIDDEN_LAST).contains(&byte)).then_some(byte)
    };
    let mut shown = Vec::with_capacity(bytes.len());
    let mut is_damaged = false;
    let mut bytes = bytes.iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        if byte != META {
            shown.push(byte);
        } else if let Some(it_hid) = bytes.peek().copied().and_then(hidden) {
            shown.push(it_hid);
            bytes.next();
        } else {
            is_damaged = true;
        }
    }
    (shown, is_damaged)
}
