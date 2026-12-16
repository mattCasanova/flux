# Working on Flux

Flux is a solo, long-horizon project. Forks are welcome, and an
issue with real steps to reproduce is the most useful thing to send.
This page is for anyone, person or agent, who changes the code.

The short of it: **a change is done when `scripts/gate.sh` passes.**
The rules below are not asked of you on trust. Each is checked by a
machine, and the check is named beside it.

## Setting up

```sh
rustup show                     # installs the pinned toolchain (rust-toolchain.toml)
git config core.hooksPath scripts/hooks
cargo install --locked cargo-deny@0.21.0 cargo-machete@0.9.1 cargo-mutants@27.1.0
```

Node 22.12 or newer is needed for the copied-code check (it runs
`jscpd` through `npx`; nothing is installed).

## The two gates

| | What it runs | When |
|---|---|---|
| `scripts/gate.sh --quick` | format, every lint for macOS and Linux, the rules on the source tree | the pre-commit hook, about 5 s |
| `scripts/gate.sh` | all of that, then unused dependencies, advisories and licences, copied code, docs, tests, mutation tests on the lines changed, and the scene pictures before and after | before a merge, and by CI on every push, about 3 min |

Run the full gate as CI does on a Mac: `FLUX_REQUIRE_GPU=1
scripts/gate.sh`. Without that variable the GPU tests skip
themselves and the pictures are not compared; the last lines say so.

## What the gate holds you to

**Lints** (`Cargo.toml` `[workspace.lints]`, `clippy.toml`). Every
warning is an error. Clippy's pedantic and nursery groups are on.

- No `unwrap`, `expect`, `panic!`, `assert!`, indexing or string
  slicing in shipped code. Tests may.
- No bare `as`: a conversion that loses nothing is `From`; one that
  can is a named function in `flux_types::num`.
- No `#[allow]`. An exception is `#[expect(lint, reason = "…")]` on
  the smallest item, with a reason that is true.
- A function is at most 60 lines, 5 arguments (`self` counts), and
  cognitive complexity 15. Tests too.

**Rules on the source** (`crates/flux-rules`, explained in
[docs/architecture-rules.md](docs/architecture-rules.md)).

- A file is at most 500 lines, its tests included, and holds one
  subject. A line is at most 250 characters.
- Which crate may depend on which is a table. The model crates build
  with no window and no GPU; the renderer knows no panes or shells.
- One door each: `unsafe`, starting a program, starting a thread,
  reading the clock, writing a file, reading the environment. A new
  use goes through the door or the list is changed on purpose.
- Only `App::run_action` acts on an `Action`. Keys, the menu bar and
  the palette all end there.
- A match on one of Flux's own enums lists its variants: no `_`.
- An error is not dropped. Log what was expected and what was found,
  or return it. A fallback that hides a should-not-happen is a bug.

**Tests that mean something** (`scripts/mutants.sh`). The model
crates are broken one small way at a time; a break no test notices
fails the gate. So a new function in those crates needs a test that
pins what it returns, not only that it runs. A test for a fix must
fail without the fix.

**No copied code** (`scripts/duplicates.sh`). Shipped code has none.
If two places need the same thing, one of them owns it.

**Pictures** (`scripts/scenes.sh`). The renderer's scenes are drawn
before and after. A picture that changes must be named, with the
reason, in `crates/flux-renderer/tests/scenes/changed.md`.

**Dependencies** (`deny.toml`). A new third-party package needs the
owner's yes first. Licences must suit an MIT program; a known
advisory or a yanked version fails.

## Loosening a rule

Sometimes a rule is wrong for a case. Then change it in the open:
raise the number, add the exception, or edit the gate, and add one
line to `crates/flux-rules/loosened.md` saying what and why. The
gate fails until that line is there. Old lines are never edited.

Do not work round a rule with another spelling. The rules read text
and can be dodged; that is a hole to report, not a way through.

## How a change is made

1. Branch from `master`: `feat/…`, `fix/…`, `refactor/…`, `chore/…`.
2. Commits follow Conventional Commits: a subject of 50 characters
   or fewer, imperative, no full stop. Each commit passes the gate by
   itself; squash a series that does not.
3. `FLUX_REQUIRE_GPU=1 scripts/gate.sh` passes.
4. Merge with `--no-ff`. CI runs the same script.

## What Flux will not take

No AI features, no telemetry, no account, no cloud. No code copied
from a project whose licence does not suit MIT.

## Prose

Comments, docs, log lines and commit messages are written plainly:
short words, the active voice, no figure of speech, no word that can
be cut. A doc comment says what the thing does, not how the author
felt about it.
