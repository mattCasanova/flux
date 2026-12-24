# flux-paths

Where Flux keeps its files, and the only crate that
reads the environment for them: `config` gives the settings folder
(`~/.config/flux`, or under `$XDG_CONFIG_HOME`) and `state` the one
Flux writes for itself (`~/.local/state/flux`, or under
`$XDG_STATE_HOME`), each a `NoFolder` error when nothing names one.
`main` asks it and hands each crate its folder; no other crate
works a folder out. It depends on none of Flux's crates.
`config` and `state` read the real environment, so its one public
test is of `NoFolder` (`tests/flux_paths_tests.rs`); the rule that
picks a folder is private, handed a made-up environment by the
tests at the foot of `folder.rs`.
