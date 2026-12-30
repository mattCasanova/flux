use std::time::Duration;

pub(crate) const ON_A_MAC: bool = cfg!(target_os = "macos");

// The system's own, by their whole paths: neither is looked for along a
// search path, which a person may have set to anything.
pub(crate) const ID: &str = "/usr/bin/id";
pub(crate) const GETENT: &str = "/usr/bin/getent";

// `id -P` prints the record of whoever runs it, on a Mac alone. Elsewhere
// `id -u` prints their number, and `getent passwd` the record of that
// number.
pub(crate) const WHOLE_RECORD: &str = "-P";
pub(crate) const OWN_NUMBER: &str = "-u";
pub(crate) const ACCOUNTS: &str = "passwd";

// A record is one line of fields, its shell the last. A Mac prints ten
// and `getent` seven.
pub(crate) const BETWEEN_FIELDS: u8 = b':';
pub(crate) const END_OF_LINE: u8 = b'\n';
pub(crate) const FEWEST_FIELDS: usize = 7;
pub(crate) const FROM_THE_ROOT: u8 = b'/';

// Flux waits this long before its window opens, at the most. A system
// that keeps its accounts on a network can take longer: the shell is then
// chosen as if nothing had been asked.
pub(crate) const LIMIT: Duration = Duration::from_secs(1);
// Far more than a record holds.
pub(crate) const MOST_OUTPUT: usize = 4 * 1024;
pub(crate) const READ_AT_ONCE: usize = 1024;
// How long is slept where nothing new was printed. Time is counted in
// these, so no clock is read.
pub(crate) const TICK: Duration = Duration::from_millis(1);
// A killed process ends at once, unless the system holds it in a call
// that cannot be cut short. Past this many ticks it is left.
pub(crate) const TRIES_AFTER_A_KILL: u32 = 1000;
