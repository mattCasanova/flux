// The old Flux's: how many commands a history keeps.
pub const MOST_COMMANDS: usize = 10_000;

// The most a shell's mark says of a line (`flux-marks`, `MOST_BYTES`). A
// longer one in a file is a person's data, and no command to type again. So
// it is the most a box is typed full with.
pub const MOST_COMMAND_BYTES: usize = 64 * 1024;

// The old Flux's: how far apart, in seconds, Flux's note of a command and
// the shell's may be and still be of the one run. Flux notes when it heard
// of it, the shell when it began.
pub(crate) const SAME_RUN: u64 = 2;

// The old Flux's: how many commands from the end of the shell's file as it
// was are looked for in the file as it is, where it keeps no times.
pub(crate) const TAIL: usize = 8;

// What ends a line of Flux's own file that a write left cut short. No
// command holds the first, so the line is read as none.
pub const ENDS_A_CUT_LINE: &str = "\0\n";

// A line with a time, in either file: this, when, a colon, how long it took,
// a semicolon, and the command.
pub(crate) const TIMED: &[u8] = b": ";

// zsh hides some bytes in its file, each behind this one with one bit of it
// turned: those it uses for itself inside, which are NUL and all from this
// one to the last (its `Meta` to `Marker`, as zsh 5.9 has them).
pub(crate) const META: u8 = 0x83;
pub(crate) const HIDDEN_LAST: u8 = 0xa2;
pub(crate) const TURNED: u8 = 0x20;

// Before the seconds of a line of bash's file that says when the next ran.
pub(crate) const BASH_TIME: &[u8] = b"#";

// What begins a command's line in fish's file, and the line under it that
// says when it ran. In a command a newline is the two bytes `\n`, and a
// backslash is two of itself.
pub(crate) const FISH_COMMAND: &[u8] = b"- cmd: ";
pub(crate) const FISH_WHEN: &[u8] = b"  when: ";
pub(crate) const FISH_ESCAPE: u8 = b'\\';
pub(crate) const FISH_NEWLINE: u8 = b'n';

// In seconds. The old Flux's month and year.
pub(crate) const MINUTE: u64 = 60;
pub(crate) const HOUR: u64 = 60 * MINUTE;
pub(crate) const DAY: u64 = 24 * HOUR;
pub(crate) const WEEK: u64 = 7 * DAY;
pub(crate) const MONTH: u64 = 30 * DAY;
pub(crate) const YEAR: u64 = 365 * DAY;
