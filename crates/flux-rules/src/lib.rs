//! Rules the Flux source tree is held to, written as tests.
//!
//! Nothing here ships and no crate depends on this one. Its tests
//! read the source of the others and fail when a rule is broken. The
//! gate runs them (`scripts/gate.sh`), and so does the pre-commit
//! hook.
//!
//! What clippy can check is in `Cargo.toml` and `clippy.toml`. What
//! it cannot is here.

#[cfg(test)]
mod file_length;
#[cfg(test)]
mod source;
