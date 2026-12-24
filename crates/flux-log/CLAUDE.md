# flux-log

Flux's logging. The only crate that names flexi_logger,
and no flexi_logger type is in its public API.
It knows nothing of Flux: `main` hands `flux_log::start` a
`LogConfig` (name, file name, version, commit, issues link, and
the crates whose lines are written only as warnings and errors)
and the folder to write in. Those crates' lines below a warning
are refused by a filter on the logger (`quiet.rs`), after the
level the environment asks for has had its say, so no level
asked for lets them in; a crate is told by a line's target, its
name or its name and a module's.
Its public tests are five, of `chain` and `LogError`
(`tests/flux_log_tests.rs`). `start` sets the process's one logger
and its panic hook, so no test calls it: the rest stay at the foot
of their files, of what is not public, the level the environment
names (`logger.rs`), which line is written (`quiet.rs`) and a
crash report's name and text (`crash.rs`).
