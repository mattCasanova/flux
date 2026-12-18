# Working on Flux

Flux is a solo, long-horizon project. Forks are welcome, and an
issue with real steps to reproduce is the most useful thing to send.
This page is for anyone, person or agent, who changes the code.

The short of it: **a commit is done when `scripts/gate.sh --quick`
passes.** GitHub runs the whole of `scripts/gate.sh` on each push to
`master` and each pull request. The rules below are not asked of you
on trust. Each is checked by a machine, and the check is named
beside it.

## Setting up

```sh
rustup show                     # installs the pinned toolchain (rust-toolchain.toml)
git config core.hooksPath scripts/hooks   # the pre-commit and pre-push hooks
cargo install --locked cargo-deny@0.21.0 cargo-machete@0.9.1 cargo-mutants@27.1.0
```

Node 22.12 or newer is needed for the copied-code check (it runs
`jscpd` through `npx`; nothing is installed).

## What runs when

| When | What runs | About |
|---|---|---|
| A commit (the pre-commit hook) | `scripts/gate.sh --quick`: format, every lint, the rules on the source, the fast tests | 35 s, once the build is warm |
| A push of any branch (the pre-push hook) | `scripts/gate.sh --push`: the same fast gate | 35 s |
| GitHub, at each push to `master` and each pull request | `scripts/gate.sh`, all of it, once on macOS (with `FLUX_REQUIRE_GPU=1`) and once on Linux. A failure is the notification | |
| GitHub, once a week | every mutation test; how much of the code the tests run (printed, not judged); every scene picture against the tree of eight days ago | |

All of it is the quick gate, then: no unused dependency, advisories
and licences, no copied code, the docs build, the slow tests (the
app harness, git, the shell tests, the picture tests), mutation
tests on the lines changed, and the scene pictures before and after.

CI runs the full gate. To run the same thing by hand on a Mac:
`FLUX_REQUIRE_GPU=1 scripts/gate.sh`. What the table does not say:

- **The scene pictures are compared only on a Mac with
  `FLUX_REQUIRE_GPU=1`.** Without the variable the GPU tests skip
  themselves too. On Linux no picture is compared at all. The gate's
  last lines say what was not run.
- **The lints run for macOS and for Linux only on a Mac.** A Linux
  machine, CI's among them, lints for Linux alone: code under
  `cfg(target_os = "macos")` is linted nowhere but on a Mac.
- **`FLUX_OFFLINE=1` leaves two checks out:** known advisories and
  copied code. The last line says so. CI never sets it.
- **A hook checks the folder as it is, not the commit.** A commit
  made with other changes lying in the tree, or a push from a tree
  that is not clean, was not what the hook looked at. Nothing stops
  `--no-verify` either; CI is the check that cannot be skipped.

## What the gate holds you to

**Lints** (`Cargo.toml` `[workspace.lints]`, `clippy.toml`). Every
warning is an error. Clippy's pedantic and nursery groups are on.

- No `unwrap`, `expect`, `panic!`, `assert!` or indexing in shipped
  code. Tests may. No string slicing (`&text[a..b]`) anywhere, tests
  included: clippy has no setting that lets tests off.
- A `for` loop does not run over a hash map or a hash set (the
  order changes from run to run): sort first. The lint sees `for`
  loops only. A test does not assert
  `is_ok()` or `is_err()`: it unwraps, so a failure shows the error.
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
  The shapes a fallback takes (`.ok()`, `unwrap_or`, `map_or`,
  `let _name =` and more) are counted, and a count only goes down.
- Global state is named: each `static` spelled in a way the rule
  knows to mean "can change" is on a list with its reason, and the
  list only gets shorter. What it cannot see is under "Global
  state", "Cannot see", in the same doc.

**Tests that mean something** (`scripts/mutants.sh`). The model
crates are broken one small way at a time; a break no test notices
fails the gate. So a new function in those crates needs a test that
pins what it returns, not only that it runs. A test for a fix must
fail without the fix.

**No copied code** (`scripts/duplicates.sh`). Shipped code has none.
If two places need the same thing, one of them owns it. (Not checked
with `FLUX_OFFLINE=1`: the tool is fetched.)

**Pictures** (`scripts/scenes.sh`, on a Mac with
`FLUX_REQUIRE_GPU=1`). The renderer's scenes are drawn before and
after. A picture that changes must be named, with the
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

## Not checked by any tool

These are asked of you and no machine looks:

- the form of a commit's subject (Conventional Commits, 50
  characters, imperative);
- that each commit of a series passes the gate by itself (the hooks
  and CI see the last tree only);
- that a merge is made with `--no-ff`;
- the owner's yes for a new dependency (`cargo deny` checks its
  licence, its source and its advisories, not whether it was asked
  for);
- that a file holds one subject (only its length is measured);
- an iterator chain over a hash map or set whose result depends on
  the order (`.values().max_by_key(…)`, `.iter().next()`,
  `.keys().collect::<Vec<_>>()`): the lint reads `for` loops only;
- "no AI features, no telemetry, no account, no cloud": nothing
  reads the code for these.

## How a change is made

1. Branch from `master`: `feat/…`, `fix/…`, `refactor/…`, `chore/…`.
2. Commits follow Conventional Commits: a subject of 50 characters
   or fewer, imperative, no full stop. Each commit passes the quick
   gate by itself; squash a series that does not.
3. The commit hook passes (`scripts/gate.sh --quick`).
4. Merge with `--no-ff`. Push when the batch is ready to try. The
   push runs the same fast gate. CI then runs the full gate on
   `master`. Watch that run: it is the check that counts.

## What Flux will not take

No AI features, no telemetry, no account, no cloud. No code copied
from a project whose licence does not suit MIT.

## Prose

Comments, docs, log lines and commit messages are written plainly:
short words, the active voice, no figure of speech, no word that can
be cut. A doc comment says what the thing does, not how the author
felt about it.
