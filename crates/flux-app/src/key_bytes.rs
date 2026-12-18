//! The bytes a key press sends, as the app names them.
//!
//! The encoder lives in `flux-keys`, which a test can call with no
//! window. It is not part of the action table.

pub(crate) use flux_keys::key_bytes::{Asked, bytes};
