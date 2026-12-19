# Flux

A GPU terminal with command blocks, written in Rust.

Flux is being rebuilt from scratch, one step at a time. Today it opens
a window and clears it white.

## Build and run

```
cargo run
```

`rust-toolchain.toml` pins the compiler (Rust 1.100.1); rustup
installs it on the first build.

## Layout

- `crates/flux-window`: the window and its event loop.
- `crates/flux-renderer`: drawing with the GPU.
- `crates/flux-engine`: the app, and the `flux` binary.
- `old/`: the previous Flux (0.6.0), kept to port from. It still
  builds and runs on its own: `cd old && cargo run`.

## License

MIT
