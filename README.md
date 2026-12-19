# Flux

A GPU terminal with command blocks, written in Rust.

Flux is being rebuilt from scratch, one step at a time. Today it opens
a white window, draws a panel and a square that follows the mouse
(it changes color while you click), and logs the keys and mouse it
gets (`RUST_LOG=info,flux=debug`).

## Build and run

```
cargo run
```

`rust-toolchain.toml` pins the compiler (Rust 1.100.1); rustup
installs it on the first build.

Logs go to `~/.local/state/flux/` (`$XDG_STATE_HOME/flux` when that
is set): `flux_rCURRENT.log`, and a report in `crashes/` for each
crash. Nothing is sent anywhere. `RUST_LOG` sets the level (`info`
when unset).

## Layout

- `crates/flux-window`: the window and its event loop.
- `crates/flux-renderer`: drawing with the GPU.
- `crates/flux-engine`: the app, and the `flux` binary.
- `crates/flux-log`: where log lines go, and crash reports.
- `old/`: the previous Flux (0.6.0), kept to port from. It still
  builds and runs on its own: `cd old && cargo run`.

## License

MIT
