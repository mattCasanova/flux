use std::time::Duration;

pub(crate) const HISTORY_THREAD: &str = "flux-history";
// The old Flux's, in the folder of what it keeps for the person.
pub(crate) const OWN_FILE: &str = "history";
// As the log calls the two files, whose paths it never says.
pub(crate) const OWN_NAME: &str = "Flux's own history file";
pub(crate) const SHELLS_NAME: &str = "the shell's history file";
// The most that is read of either file, from its end: some 100,000 commands,
// which is ten times as many as a history keeps.
pub(crate) const MOST_BYTES: u64 = 8 * 1024 * 1024;
// How long Flux waits as it closes for the last commands to be on the disk.
// One that takes longer may never answer.
pub(crate) const LAST_WRITES: Duration = Duration::from_secs(1);

pub(crate) const LOOKUPS_THREAD: &str = "flux-lookups";
// The old Flux's. Of a folder that holds more, as many as are come to first.
pub(crate) const MOST_ENTRIES: usize = 10_000;
// The old Flux's: of a folder that holds more, a card says no more than that.
pub const MOST_COUNTED: usize = 1_000;
// How long one folder may take before a question asked after it is given a
// thread of its own: a hundred times what ten thousand entries take.
pub(crate) const IS_LATE: Duration = Duration::from_millis(300);
// Each one more than the first is held by a folder that may never answer.
pub(crate) const MOST_THREADS: usize = 4;
