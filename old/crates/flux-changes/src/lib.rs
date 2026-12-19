//! What git says has changed in a repository, read into values: the
//! files `git status` lists, a file's diff, the lines each file
//! gained and lost, the repository's filter drivers, and its local
//! branches.
//!
//! Each parser is a pure function from the bytes git printed to a
//! value, or to an error that names the record it could not read.
//! Nothing here starts a program, reads the clock or opens a file:
//! `flux-git` asks git and hands over what it printed.

pub mod branches;
pub mod diff;
pub mod filters;
pub mod numstat;
pub mod path;
pub mod records;
pub mod status;

#[cfg(test)]
mod tests;
