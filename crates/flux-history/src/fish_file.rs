use crate::constants::{FISH_COMMAND, FISH_ESCAPE, FISH_NEWLINE, FISH_WHEN};
use crate::entry::Entry;
use crate::lines::{Begins, whole};

// What fish's file holds, oldest first. Each command is a line of
// `- cmd: ` and the command, with a line of `  when: ` and seconds since
// 1970 under it, and then lines of the paths it named, which are not read.
// A newline in a command is written `\n`, and a backslash twice.
#[must_use]
pub fn of_fish(bytes: &[u8], begins: Begins) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut command: Option<Vec<u8>> = None;
    let mut at = None;
    // Where the bytes begin anywhere, what is before the first command is
    // the end of one, and is none of these lines.
    for line in whole(bytes, begins, |_| false) {
        if let Some(written) = line.strip_prefix(FISH_COMMAND) {
            entries.extend(command.take().and_then(|whole| Entry::of(whole, at.take())));
            command = Some(as_typed(written));
            continue;
        }
        // A time with no command over it is that of one that was cut off.
        if let Some(when) = line.strip_prefix(FISH_WHEN).filter(|_| command.is_some()) {
            at = str::from_utf8(when)
                .ok()
                .and_then(|when| when.trim().parse().ok());
        }
    }
    entries.extend(command.and_then(|whole| Entry::of(whole, at)));
    entries
}

fn as_typed(written: &[u8]) -> Vec<u8> {
    let mut typed = Vec::with_capacity(written.len());
    let mut bytes = written.iter().copied();
    while let Some(byte) = bytes.next() {
        if byte != FISH_ESCAPE {
            typed.push(byte);
            continue;
        }
        match bytes.next() {
            Some(FISH_NEWLINE) => typed.push(b'\n'),
            // Before anything but itself it is not fish's writing, and
            // both are kept as they are.
            Some(other) if other != FISH_ESCAPE => typed.extend([FISH_ESCAPE, other]),
            Some(_) | None => typed.push(FISH_ESCAPE),
        }
    }
    typed
}
