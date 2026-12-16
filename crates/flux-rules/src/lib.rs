//! Rules the Flux source tree is held to, written as tests.
//!
//! Nothing here ships and no crate depends on this one. Its tests
//! read the source of the others and fail when a rule is broken. The
//! gate runs them (`scripts/gate.sh`), and so does the pre-commit
//! hook.
//!
//! What clippy can check is in `Cargo.toml` and `clippy.toml`. What
//! it cannot is here. The rules read text, not a parsed program:
//! `scan` takes the comments and the insides of strings out first,
//! so a rule is not fooled by a word in either, but a macro that
//! writes code can still get past one.

#[cfg(test)]
mod actions;
#[cfg(test)]
mod arms;
#[cfg(test)]
mod attrs;
#[cfg(test)]
mod counts;
#[cfg(test)]
mod doors;
#[cfg(test)]
mod edges;
#[cfg(test)]
mod embedded;
#[cfg(test)]
mod file_length;
#[cfg(test)]
mod globals;
#[cfg(test)]
mod known;
#[cfg(test)]
mod layers;
#[cfg(test)]
mod layout;
#[cfg(test)]
mod limits;
#[cfg(test)]
mod matching;
#[cfg(test)]
mod modules;
#[cfg(test)]
mod scan;
#[cfg(test)]
mod scope;
#[cfg(test)]
mod shipped;
#[cfg(test)]
mod source;
#[cfg(test)]
mod swallowed;
#[cfg(test)]
mod toml;
#[cfg(test)]
mod tripwire;
