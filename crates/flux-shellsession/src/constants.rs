// The most the reader feeds the terminal under one hold of the lock,
// so whoever draws waits for no more than this much to be read.
// Alacritty's figure, to start with; step T7 measures.
pub(crate) const STEP_BYTES: usize = 64 * 1024;

pub(crate) const READER_THREAD: &str = "flux-shell-reader";
pub(crate) const WRITER_THREAD: &str = "flux-shell-writer";
