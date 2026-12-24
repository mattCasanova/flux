use crate::entry::Entry;
use crate::lines::{Begins, timed, whole};

// Flux's own file, as the old Flux wrote it, so each reads the other's: a
// line a command, `: <when>:0;<command>`, with a line's end in the command
// written `\n` and a backslash `\\`. A line with no time is from before
// Flux kept any, when a line's end alone was written another way.
#[must_use]
pub fn of_flux(bytes: &[u8], begins: Begins) -> Vec<Entry> {
    whole(bytes, begins, |_| false)
        .filter_map(|line| match timed(line) {
            Some((at, command)) => Entry::of(unescaped(command, true), Some(at)),
            None => Entry::of(unescaped(line, false), None),
        })
        .collect()
}

#[must_use]
pub fn own_line(entry: &Entry) -> String {
    let command = entry.command();
    match entry.at() {
        Some(at) => {
            let command = command.replace('\\', "\\\\").replace('\n', "\\n");
            format!(": {at}:0;{command}\n")
        }
        None => format!("{}\n", command.replace('\n', "\\n")),
    }
}

fn unescaped(written: &[u8], backslashes_too: bool) -> Vec<u8> {
    let mut command = Vec::with_capacity(written.len());
    let mut bytes = written.iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        let stands_for = match (byte, bytes.peek()) {
            (b'\\', Some(b'n')) => Some(b'\n'),
            (b'\\', Some(b'\\')) if backslashes_too => Some(b'\\'),
            _ => None,
        };
        if stands_for.is_some() {
            bytes.next();
        }
        command.push(stands_for.unwrap_or(byte));
    }
    command
}
