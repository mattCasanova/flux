# Loosened

The record of every time the gate was loosened or its own files were
touched. `nothing_is_loosened` (`crates/flux-rules/src/tripwire.rs`)
compares the tree with the commit a change started from and fails
until each thing below that the change did has a line here, added
by that change:

* `clippy.toml`: a key added, a key taken away, a banned path taken
  off a `disallowed-*` list, or a value changed. Not named, because
  they can only be stricter: one of the three limits going down, a
  ban list gaining an entry (or a new ban list), an `allow-*` going
  to `false`, an `allow-*-in-tests = true` taken away.
* The lint tables of the top `Cargo.toml`: a lint turned down or
  taken away, a lint newly set to `allow`, a lint's `priority`
  changed.
* An `#[expect]` that was not there before. Each is known by its
  file, the lints it names and the line of code it stands on, so one
  that gains a lint, or moves to cover more, is a new one. Removing
  one is not named.
* A number in `crates/flux-rules/src/limits.rs` raised or taken away.
* Any change at all, stricter or not, to a gate file, and any such
  file added or removed: everything under `scripts/`,
  `.github/workflows/` and `crates/flux-rules/src/`;
  `crates/flux-rules/Cargo.toml`; and any `deny.toml`,
  `rust-toolchain.toml`, `rust-toolchain`, `rustfmt.toml` or
  `.rustfmt.toml`. So the rules' own code is watched too: a rule's
  test that is emptied, ignored or removed is a changed file.
* The `[workspace]` table of the top `Cargo.toml` (which crates are
  members) and any `[profile.*]` table changed, added or removed.

A line is `- <the thing, in the words the test prints>: <why>`, and
the why is at least three words. The lines of this file that start
with `- ` are the record (so the list above is written with `*`). A
line that was here at the base is never edited, moved or removed,
and new lines go at the end; the test checks that too. The words
above the record may be reworded. A new line that names something
the change does not do is refused.

This cannot stop a change that takes the test itself away: that
change would be one more line here. It makes a loosening visible, in
one place; it does not make it impossible.

## The record

- gate scripts/gate.sh changed: stricter. Every cargo call takes `--locked`; the full gate now also runs `cargo deny check` and `cargo machete`.
- gate .github/workflows/ci.yml changed: stricter. The whole history is fetched and `FLUX_BASE` set, so the tripwire has a commit to compare with; cargo-deny and cargo-machete are installed at pinned versions.
- gate crates/flux-rules/src/file_length.rs changed: the list of files let past the length limit is gone (no file is over 500 lines); the line-length rule and the looser match of size-hiding attributes are added. Four tests of the list went with it.
- gate crates/flux-rules/src/lib.rs changed: declares the new rule modules; nothing was taken out.
- gate crates/flux-rules/src/source.rs changed: reads the whole repository, not only `crates/`, and tells test code from shipped code by a parsed `cfg`, not by matching text.
- gate crates/flux-rules/src/attrs.rs added: reads attributes and `cfg` conditions with balanced brackets, for the rules below.
- gate crates/flux-rules/src/layout.rs added: new rules. Rust only in workspace crates, every file declared, every member takes the workspace lints, no second lint config.
- gate crates/flux-rules/src/limits.rs added: the rules' two numbers in one file the tripwire compares.
- gate crates/flux-rules/src/modules.rs added: works out which file each `mod` line names.
- gate crates/flux-rules/src/scan.rs added: the scanner every text rule reads through, so a comment or a string fools none.
- gate crates/flux-rules/src/scan/tests.rs added: tests of the scanner.
- gate crates/flux-rules/src/shipped.rs added: new rules. No assert in shipped code, no `cfg` that hides code from the lints.
- gate crates/flux-rules/src/toml.rs added: a small reader for `clippy.toml` and the lint tables.
- gate crates/flux-rules/src/tripwire.rs added: the tripwire itself, which this file is the record of.
- gate crates/flux-rules/src/tripwire/compare.rs added: the tripwire's comparison of `clippy.toml`, the lint tables and the limits.
- gate crates/flux-rules/src/tripwire/expects.rs added: the tripwire's comparison of every `#[expect]`.
- gate crates/flux-rules/src/tripwire/gate.rs added: the tripwire's list of gate files, this crate's code among them.
- gate crates/flux-rules/src/tripwire/record.rs added: the tripwire's check that this record is only added to.
- gate crates/flux-rules/src/tripwire/tests.rs added: tests of the tripwire.
- gate deny.toml added: the rules `cargo deny` holds dependencies to. It ignores two advisories, by id and with the reason, in quick-xml under wayland-scanner.
- gate rust-toolchain.toml added: pins the compiler to 1.94.1, the version CI already used.
- gate .github/workflows/release.yml changed: stricter. The release build takes `--locked`, so it builds the versions the gate checked.
- gate scripts/gate.sh changed: the step that grepped `cargo tree -p flux-mux` for a window or GPU package is gone; the rule `no_gui_is_beneath_the_model` (`edges.rs`) asks the same of all five model crates, with tests and build scripts counted and `muda` added to the list.
- gate crates/flux-rules/src/lib.rs changed: declares the new rule modules below; nothing was taken out.
- gate crates/flux-rules/src/limits.rs changed: gains five counts of shapes that may hide a dropped error, each pinned at today's number (32, 4, 3, 18, 11); the two limits already there are as they were.
- gate crates/flux-rules/src/known.rs added: what a rule found, and the list of places it lets be by name, each with its reason; an entry nothing needs fails.
- gate crates/flux-rules/src/edges.rs added: new rules. Which Flux crate may depend on which, and no window or GPU package beneath the model, both read from `cargo tree`.
- gate crates/flux-rules/src/doors.rs added: new rules. `wgpu`, `winit`, `unsafe`, a started program, a started thread, both clocks, file writes, the environment, PTY writes and waits on the GPU, each only in the files named.
- gate crates/flux-rules/src/doors/tests.rs added: tests of the doors on made-up code.
- gate crates/flux-rules/src/layers.rs added: new rules. The renderer names no model crate; the app's model files name no view, with today's eight such lines named.
- gate crates/flux-rules/src/arms.rs added: reads a `match` and its arms from squeezed code, for the three rules that look at arms.
- gate crates/flux-rules/src/matching.rs added: new rules. One place acts on an `Action`; a match on Flux's own enum has no `_ =>` arm, with one such match named.
- gate crates/flux-rules/src/swallowed.rs added: new rules. No closure or `Err` arm drops the error it is handed without a log, and no failed send is thrown away, with two arms named.
- gate crates/flux-rules/src/counts.rs added: new rules. The five counts in `limits.rs` are held to today's numbers, from above and from below.
- gate scripts/mutants.sh added: new. It runs the mutation tests: every crate whole, or with `--changed` only the lines a change touches; it fails on a break no test catches and on a hang it does not know. Not yet called by gate.sh.
- gate crates/flux-rules/src/scope.rs added: finds the function and the `impl` a place is in, so an exception can be for one function and `Self::` can be read as its type.
- gate crates/flux-rules/src/actions.rs added: the rule on `Action` rewritten and moved here from `matching.rs`. Every naming of a variant is a read or a build; reads are for named functions, builds for named files; an alias or glob of the enum is refused.
- gate crates/flux-rules/src/doors/world.rs added: the doors on files and the environment, moved from `doors.rs`, with more spellings refused (grouped and renamed imports, links, `set_len`, sockets, `tempfile`) and two new doors: the user's folders (`dirs::`) and the build's environment (`env!`).
- gate crates/flux-rules/src/swallowed/sends.rs added: the rule on thrown-away sends, moved from `swallowed.rs` and widened to a send anywhere in its statement.
- gate crates/flux-rules/src/swallowed/tests.rs added: tests of the swallowed-error rules, moved from `swallowed.rs`, with tests of the spellings now refused.
