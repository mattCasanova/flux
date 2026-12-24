# flux-paths

Where Flux keeps its files, and the only crate that
reads the environment for them: `config` gives the settings folder
(`~/.config/flux`, or under `$XDG_CONFIG_HOME`), `state` the one
Flux writes for itself (`~/.local/state/flux`, `$XDG_STATE_HOME`), `data`
the one of what is the person's (`~/.local/share/flux`, `$XDG_DATA_HOME`),
each a `NoFolder` error when nothing names one.
`main` asks it and hands each crate its folder; no other crate
works a folder out. It depends on none of Flux's crates.
The three read the real environment, so the one public test is of
`NoFolder`; the rule that picks a folder is private, and tested at
the foot of `folder.rs`.
