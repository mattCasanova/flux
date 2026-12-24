// What an OSC's parts are joined by, and so the one printable
// character besides the escape that a line or a folder is never sent
// with as it is.
pub(crate) const BETWEEN_PARTS: u8 = b';';

// The OSC every terminal's shell marks are sent on, as its payload
// begins: iTerm2's, kitty's and fish's own come here too.
pub(crate) const SHELL_MARK: &[u8] = b"133;";

// The kinds. The first four are the letters every terminal uses.
// The last is Flux's own: no other terminal's marks have it.
pub(crate) const PROMPT_START: &[u8] = b"A";
pub(crate) const PROMPT_END: &[u8] = b"B";
pub(crate) const COMMAND_START: &[u8] = b"C";
pub(crate) const COMMAND_END: &[u8] = b"D";
pub(crate) const FOLDER: &[u8] = b"F";

// What each part begins with, and the one that is whole as it
// stands.
pub(crate) const SIGNATURE_IS: &[u8] = b"flux=";
pub(crate) const LINE_IS: &[u8] = b"line=";
pub(crate) const LINE_TOO_LONG: &[u8] = b"line-too-long";
pub(crate) const RUN_TIME_IS: &[u8] = b"ms=";
pub(crate) const FOLDER_IS: &[u8] = b"folder=";

pub(crate) const ESCAPE: u8 = b'%';

// A folder is named from here, as every shell's `PWD` is.
pub(crate) const ROOT: u8 = b'/';

// The most bytes of a line or a folder, once read: 64 KiB. Every byte
// escaped is three times that, a tenth of the 2 MiB at which the
// screen no longer hands an OSC on, so a line too long is still a
// command that started. It is far past any line a person reads, each
// block keeps its own, and a shell may take a second to escape so
// much (bash 3.2, measured, with no letter of it plain).
pub(crate) const MOST_BYTES: usize = 64 * 1024;

// 128 bits, which nobody guesses.
pub(crate) const NONCE_BYTES: usize = 16;
