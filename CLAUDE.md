# Flux: notes for an agent

Read [CONTRIBUTING.md](CONTRIBUTING.md) first: it is the whole of
how work is done here, and it applies to you as it does to a person.
[docs/architecture-rules.md](docs/architecture-rules.md) says how the
code is put together and what checks hold it so.

What follows is only what an agent gets wrong that a person would
not.

- **Done means the gate passed.** Run `FLUX_REQUIRE_GPU=1
  scripts/gate.sh` with the sandbox off (the GPU tests, the PTY
  tests, `cargo deny` and `npx` need it) and report its last lines.
  Do not say a change works because it compiles.
- **The pre-commit hook checks the working tree, not the commit.**
  A series of commits can each be broken while the last is whole.
  Check each, or make one commit.
- **Never bypass the hook** (`--no-verify`), and never dodge a rule
  with another spelling. If a rule is in the way, loosen it in the
  open: see "Loosening a rule" in CONTRIBUTING.md.
- **No new third-party dependency without the owner's yes.** That
  includes dev-dependencies and tools.
- **No silent default.** `unwrap_or_default()`, `.ok()`, `_ => {}`
  on a state that should not happen is the bug this project is
  built to prevent. Log it or return it. The counts of these only go
  down (`crates/flux-rules/src/limits.rs`).
- **A refactor proves it changed nothing.** For drawing code, the
  scene pictures are byte-identical (`scripts/scenes.sh`). For logic,
  compare old and new on generated input, or show the tests cover it
  (`scripts/mutants.sh --changed`).
- **A test for a fix asserts the right result,** not only that
  nothing crashed, and is seen to fail without the fix.
- **Split by meaning.** A function or file over its limit is cut
  where the parts have names, never at the line count.
- **In a shared tree, touch only your paths,** and never run
  `git stash`, `checkout`, `reset` or `clean` there. Scratch files
  go outside the repository.
- **Say what you did not verify.** A report lists what ran, what did
  not, and what is still open.
