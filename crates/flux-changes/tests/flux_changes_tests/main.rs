// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod counts;
mod filters;
mod path;
mod status;
mod totals;

// git's output written by hand, with the edges real repositories seldom
// give and what git never writes. The tests that read a real git's are
// `flux-git`'s.

use flux_changes::GitPath;

const HASH: &str = "0123456789abcdef0123456789abcdef01234567";

fn path(name: &str) -> GitPath {
    GitPath::new(name.as_bytes()).unwrap_or_else(|why| panic!("{name}: {why}"))
}

// A `1` record of `git status`.
fn ordinary(xy: &str, sub: &str, path: &str) -> String {
    format!("1 {xy} {sub} 100644 100644 100644 {HASH} {HASH} {path}\0")
}

fn renamed(xy: &str, to: &str, from: &str) -> String {
    format!("2 {xy} N... 100644 100644 100644 {HASH} {HASH} R90 {to}\0{from}\0")
}
