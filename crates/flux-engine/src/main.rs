use std::process::ExitCode;

// On a Mac every allocation Flux makes is this allocator's and not
// the system's: why, and what it gained, is beside its name in the
// workspace's `Cargo.toml`.
#[cfg(target_os = "macos")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    flux_engine::run()
}
