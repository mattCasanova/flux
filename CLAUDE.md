# Flux

A GPU terminal with command blocks, in Rust. Flux is being rebuilt
from scratch, one small step at a time. The repo root is the new Flux.

## Where things are

- The root (`Cargo.toml`, `crates/`, `clippy.toml`, `deny.toml`,
  `rust-toolchain.toml`): the new Flux. All work goes here.
- `old/`: the previous Flux (0.6.0), moved whole with `git mv`, so
  `git log --follow` reaches its history. Frozen: read it to port a
  piece, never edit it. It is its own Cargo workspace on its own
  toolchain (1.94.1) and still builds and runs: `cd old && cargo run`,
  for comparing the two side by side. `old/README.md` describes it.
- The plan and its checklist: `~/workspace/flux/plans/rewrite-plan.md`.
  The rest of `~/workspace/flux/plans/` describes the old code; its
  paths (`crates/flux-app/...`) are now under `old/`.

## Layers

Built like Matt's engines: Dilithium2D (`~/src/games/Dilithium2D`:
`engine/shell/Shell.cpp`, `Application`, `platform/Window`) and
LiquidMetal2D (`~/src/games/LiquidMetal2D`: `viewControllers/` beside
`engine/`). The operating system's side and the app's side never mix.

- `flux-window`: the operating system's side, the window and its event
  loop. winit lives here and nowhere else, and no winit type is in its
  public API. It opens the window (winit makes one only inside its
  running loop), hands it to the engine, and keeps only the engine,
  which it calls through the `App` trait. The GPU reaches the window
  only through `Window`'s raw handles (`raw-window-handle`).
- `flux-renderer`: drawing with the GPU. The only crate that names
  wgpu, and no wgpu type is in its public API. It does not depend on
  `flux-window`: `Renderer::new` takes any window that gives raw
  handles, plus its size in pixels. Today it can clear the window to
  one `Color`.
- `flux-engine`: the app, and the `flux` binary. `main` gives
  `flux_window::run` a window config and `Engine::start`; the engine
  owns the window and the renderer from then on, implements `App`, and
  asks for its own redraws. It names neither winit nor wgpu.

A new crate is a new layer, made when a step needs it. Matt decides.

## Code rules

- Fixed values (names, sizes, labels, colors, settings) live in the
  crate's `constants.rs`, never inline. Text in log and error messages
  stays where it is used.
- Errors are values: a crate's own error enum, with `Display` for the
  message and `source()` keeping the cause, so a log shows the whole
  chain. No `unwrap`/`expect`/`panic!` in shipped code.
- Unit-test anything that can be tested without a window or a GPU
  (pull the pure part out into a function if needed). Tests sit in a
  `#[cfg(test)] mod tests` at the foot of the file.

## How the work goes

- One small step at a time. A step ends with something Matt runs and
  sees, the checks below passing, and a commit he says yes to.
- One agent, on the main checkout. No worktrees, no parallel agents,
  no review rounds by other agents unless Matt asks for one.
- Port, don't drag: take an old piece only when a step needs it, read
  it whole, and bring over only what fits the new layers.
- A new third-party crate waits for Matt's yes.
- No globals, singletons or mutable statics: everything hangs off an
  object that is passed in.

## Checks (from the root)

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo test
cargo deny check
cargo run            # opens the window
```

The lints are in `Cargo.toml` (carried whole from the old workspace)
and `clippy.toml`. An exception is `#[expect(lint, reason = "…")]`,
never `#[allow]`. `deny.toml` is the dependency policy: allowed
licenses, no crate with a known security advisory, crates.io only.

Inside Claude Code's sandbox the window server is blocked (a run logs
"Connection invalid"), and `cargo deny` cannot write its advisory
cache. Both need a run outside the sandbox. The old git hooks are off
(`core.hooksPath` unset); there is no CI.
