// Every record here was asked for with `-z`.
pub(crate) const END_OF_RECORD: u8 = 0;

// A scope of `git config --show-scope` that is the person's own, and not
// the repository's.
pub(crate) const OWN_SCOPES: [&[u8]; 2] = [b"system", b"global"];
pub(crate) const FILTER: &[u8] = b"filter.";

// What `git status` sets of a submodule, each in its place: another commit,
// files changed, files not tracked. A dot is one not set.
pub(crate) const SUBMODULE_FLAGS: [u8; 3] = *b"CMU";
