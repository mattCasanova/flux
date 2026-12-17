# Loosened

The record of every time the gate was loosened or its own files were
touched. `nothing_is_loosened` (`crates/flux-rules/src/tripwire.rs`)
compares the tree with the commit a change started from and fails
until each thing below that the change did has a line here, added
by that change:

* `clippy.toml`: a key added, a key taken away, a banned path taken
  off a `disallowed-*` list, or a value changed. Not named, because
  they can only be stricter: one of the three limits going down, a
  ban list gaining an entry (or a new ban list), an `allow-*` going
  to `false`, an `allow-*-in-tests = true` taken away.
* The lint tables of the top `Cargo.toml`: a lint turned down or
  taken away, a lint newly set to `allow`, a lint's `priority`
  changed.
* An `#[expect]` that was not there before. Each is known by its
  file, the lints it names and the line of code it stands on, so one
  that gains a lint, or moves to cover more, is a new one. Removing
  one is not named.
* A number in `crates/flux-rules/src/limits.rs` raised or taken away.
* Any change at all, stricter or not, to a gate file, and any such
  file added or removed: everything under `scripts/`,
  `.github/workflows/` and `crates/flux-rules/src/`;
  `crates/flux-rules/Cargo.toml`; and any `deny.toml`,
  `rust-toolchain.toml`, `rust-toolchain`, `rustfmt.toml` or
  `.rustfmt.toml`. So the rules' own code is watched too: a rule's
  test that is emptied, ignored or removed is a changed file.
* The `[workspace]` table of the top `Cargo.toml` (which crates are
  members) and any `[profile.*]` table changed, added or removed.

A line is `- <the thing, in the words the test prints>: <why>`, and
the why is at least three words. The lines of this file that start
with `- ` are the record (so the list above is written with `*`). A
line that was here at the base is never edited, moved or removed,
and new lines go at the end; the test checks that too. The words
above the record may be reworded. A new line that names something
the change does not do is refused.

This cannot stop a change that takes the test itself away: that
change would be one more line here. It makes a loosening visible, in
one place; it does not make it impossible.

## The record

- gate scripts/gate.sh changed: stricter. Every cargo call takes `--locked`; the full gate now also runs `cargo deny check` and `cargo machete`.
- gate .github/workflows/ci.yml changed: stricter. The whole history is fetched and `FLUX_BASE` set, so the tripwire has a commit to compare with; cargo-deny and cargo-machete are installed at pinned versions.
- gate crates/flux-rules/src/file_length.rs changed: the list of files let past the length limit is gone (no file is over 500 lines); the line-length rule and the looser match of size-hiding attributes are added. Four tests of the list went with it.
- gate crates/flux-rules/src/lib.rs changed: declares the new rule modules; nothing was taken out.
- gate crates/flux-rules/src/source.rs changed: reads the whole repository, not only `crates/`, and tells test code from shipped code by a parsed `cfg`, not by matching text.
- gate crates/flux-rules/src/attrs.rs added: reads attributes and `cfg` conditions with balanced brackets, for the rules below.
- gate crates/flux-rules/src/layout.rs added: new rules. Rust only in workspace crates, every file declared, every member takes the workspace lints, no second lint config.
- gate crates/flux-rules/src/limits.rs added: the rules' two numbers in one file the tripwire compares.
- gate crates/flux-rules/src/modules.rs added: works out which file each `mod` line names.
- gate crates/flux-rules/src/scan.rs added: the scanner every text rule reads through, so a comment or a string fools none.
- gate crates/flux-rules/src/scan/tests.rs added: tests of the scanner.
- gate crates/flux-rules/src/shipped.rs added: new rules. No assert in shipped code, no `cfg` that hides code from the lints.
- gate crates/flux-rules/src/toml.rs added: a small reader for `clippy.toml` and the lint tables.
- gate crates/flux-rules/src/tripwire.rs added: the tripwire itself, which this file is the record of.
- gate crates/flux-rules/src/tripwire/compare.rs added: the tripwire's comparison of `clippy.toml`, the lint tables and the limits.
- gate crates/flux-rules/src/tripwire/expects.rs added: the tripwire's comparison of every `#[expect]`.
- gate crates/flux-rules/src/tripwire/gate.rs added: the tripwire's list of gate files, this crate's code among them.
- gate crates/flux-rules/src/tripwire/record.rs added: the tripwire's check that this record is only added to.
- gate crates/flux-rules/src/tripwire/tests.rs added: tests of the tripwire.
- gate deny.toml added: the rules `cargo deny` holds dependencies to. It ignores two advisories, by id and with the reason, in quick-xml under wayland-scanner.
- gate rust-toolchain.toml added: pins the compiler to 1.94.1, the version CI already used.
- gate .github/workflows/release.yml changed: stricter. The release build takes `--locked`, so it builds the versions the gate checked.
- gate scripts/gate.sh changed: the step that grepped `cargo tree -p flux-mux` for a window or GPU package is gone; the rule `no_gui_is_beneath_the_model` (`edges.rs`) asks the same of all five model crates, with tests and build scripts counted and `muda` added to the list.
- gate crates/flux-rules/src/lib.rs changed: declares the new rule modules below; nothing was taken out.
- gate crates/flux-rules/src/limits.rs changed: gains five counts of shapes that may hide a dropped error, each pinned at today's number (32, 4, 3, 18, 11); the two limits already there are as they were.
- gate crates/flux-rules/src/known.rs added: what a rule found, and the list of places it lets be by name, each with its reason; an entry nothing needs fails.
- gate crates/flux-rules/src/edges.rs added: new rules. Which Flux crate may depend on which, and no window or GPU package beneath the model, both read from `cargo tree`.
- gate crates/flux-rules/src/doors.rs added: new rules. `wgpu`, `winit`, `unsafe`, a started program, a started thread, both clocks, file writes, the environment, PTY writes and waits on the GPU, each only in the files named.
- gate crates/flux-rules/src/doors/tests.rs added: tests of the doors on made-up code.
- gate crates/flux-rules/src/layers.rs added: new rules. The renderer names no model crate; the app's model files name no view, with today's eight such lines named.
- gate crates/flux-rules/src/arms.rs added: reads a `match` and its arms from squeezed code, for the three rules that look at arms.
- gate crates/flux-rules/src/matching.rs added: new rules. One place acts on an `Action`; a match on Flux's own enum has no `_ =>` arm, with one such match named.
- gate crates/flux-rules/src/swallowed.rs added: new rules. No closure or `Err` arm drops the error it is handed without a log, and no failed send is thrown away, with two arms named.
- gate crates/flux-rules/src/counts.rs added: new rules. The five counts in `limits.rs` are held to today's numbers, from above and from below.
- gate scripts/mutants.sh added: new. It runs the mutation tests: every crate whole, or with `--changed` only the lines a change touches; it fails on a break no test catches and on a hang it does not know. Not yet called by gate.sh.
- gate crates/flux-rules/src/scope.rs added: finds the function and the `impl` a place is in, so an exception can be for one function and `Self::` can be read as its type.
- gate crates/flux-rules/src/actions.rs added: the rule on `Action` rewritten and moved here from `matching.rs`. Every naming of a variant is a read or a build; reads are for named functions, builds for named files; an alias or glob of the enum is refused.
- gate crates/flux-rules/src/doors/world.rs added: the doors on files and the environment, moved from `doors.rs`, with more spellings refused (grouped and renamed imports, links, `set_len`, sockets, `tempfile`) and two new doors: the user's folders (`dirs::`) and the build's environment (`env!`).
- gate crates/flux-rules/src/swallowed/sends.rs added: the rule on thrown-away sends, moved from `swallowed.rs` and widened to a send anywhere in its statement.
- gate crates/flux-rules/src/swallowed/tests.rs added: tests of the swallowed-error rules, moved from `swallowed.rs`, with tests of the spellings now refused.
- gate scripts/gate.sh changed: stricter. The full gate now also runs the mutation tests on the lines changed and, on a Mac with `FLUX_REQUIRE_GPU=1`, compares the scene pictures; a missing Linux target fails on CI too (the branch that let a runner off is gone); it runs `scripts/duplicates.sh` (the count of copied code; not run with `FLUX_OFFLINE=1`, and the last line says so); the dependency checks moved ahead of docs and tests, and the gate ends with what each step took, a step left out shown as "not run". Each pinned tool must be the version the gate names, not only present.
- gate scripts/mutants.sh changed: `--changed` finds its base through `scripts/base.sh`, so it reads `FLUX_BASE` and refuses an empty, all-zero or unknown commit as the tripwire does; its output folder is made by `flux_out`, which refuses one inside the repository; the lists and the options are as they were.
- gate scripts/base.sh added: the tripwire's rule for the commit to compare with, in shell, read by `mutants.sh` and `scenes.sh` so both fail when there is none; and `flux_out`, which makes a script's output folder only when it lies outside the repository.
- gate scripts/scenes.sh added: new check. It renders the renderer's scenes from the base commit and from the tree on one machine and fails on a picture that differs unless the change names it in `crates/flux-renderer/tests/scenes/changed.md`; it draws nothing when no file a picture is made from differs from the base (`FLUX_SCENES_ALWAYS=1` draws all the same); `--inputs` prints those files, the ones the renderer embeds among them. A line that would excuse every scene is refused. `--report`, for the weekly job, always draws and fails only on a scene no line names. A worktree left by a killed run is removed at the next.
- gate .github/workflows/ci.yml changed: stricter. cargo-mutants 27.1.0 and Node 24 (for jscpd) are installed for the gate's new steps, the job has a 60-minute limit, and the pictures of scenes that failed are uploaded.
- gate .github/workflows/mutants.yml added: new. Weekly and on request, on Ubuntu: every mutation test, a job a crate, failing on a missed break; test coverage, printed and never judged; and, on macOS, every scene picture drawn against the tree of eight days ago (`scripts/scenes.sh --report`).
- gate scripts/duplicates.sh added: new check. It runs jscpd 4.3.0 over every Rust file and holds the copied lines to two numbers that only go down: 0 in shipped code, 163 in tests. One pair is let be by name: the two history formats' escape loops.
- gate crates/flux-rules/src/edges.rs changed: the table gains the new crate `flux-testlog` and one tests-only edge to it from each of the five crates whose tests read the log. No `ships` list has it, so no crate can ship it.
- expect shipped crates/flux-testlog/src/lib.rs [clippy::expect_used] on pub fn logged<T>(work:impl FnOnce()->T)->(T,Vec<(Level,String)>){: a test helper, linked by no shipped code. If the test binary has another logger set, no line would be read, and a test that looks for none would pass blind: it must panic there.
- gate crates/flux-rules/src/doors/world.rs changed: stricter. `zsh.rs` and `bash.rs` no longer read the environment (the one read of `HISTFILE` is in `lib.rs`), so both are off the list: five files, not seven.
- gate crates/flux-rules/src/arms.rs changed: no rule changed. The lines that find a body's braces, which `scope.rs` had a copy of, are one function here, `body_after`.
- gate crates/flux-rules/src/scope.rs changed: no rule changed. `item` calls `body_after` in `arms.rs` in place of its own copy of those lines.
- gate crates/flux-rules/src/tripwire/gate.rs changed: no rule changed. Its tests use the helper `texts` from `tripwire/tests.rs` in place of a copy of it.
- gate crates/flux-rules/src/tripwire/tests.rs changed: no test changed. The helper `texts` is made visible to the tests of `gate.rs`.
- gate crates/flux-rules/src/lib.rs changed: declares the new rule module `embedded`; nothing was taken out.
- gate crates/flux-rules/src/embedded.rs added: new rule. Every file the renderer's crates embed is on the list `scripts/scenes.sh --inputs` prints, so the scene step cannot skip a change to a shader or a font.
- clippy.toml avoid-breaking-exported-api none -> false: stricter. No crate is published, so the lints that hold back on `pub` items (clippy's default) now speak; two fired: `Renderer::render` and `capture` took `&mut self`, and now take `&self`. Neither assigns a field of `Renderer`; the GPU work goes through wgpu's shared references as before.
- gate crates/flux-rules/src/counts.rs changed: stricter. Three more shapes are counted and held to today's numbers: `.unwrap_or(…)` (53), `.map_or(…)` and `.map_or_else(…)` (40), and `let _name = …` (0), each also with its types written out (`.unwrap_or::<u8>(0)`) or a raw name (`let r#_x`). `unwrap_or_default::<…>()` is now counted with `unwrap_or_default()`; the five older numbers are as they were.
- gate crates/flux-rules/src/globals.rs added: new rule. Each `static` in shipped code that can change (`static mut`, in `thread_local!`, or with a lock, cell, once or atomic named anywhere in its type) is named with its reason, and their number, four, only goes down.
- gate crates/flux-rules/src/lib.rs changed: declares the new rule module `globals`; nothing was taken out.
- gate crates/flux-rules/src/limits.rs changed: four numbers added, none raised or removed: `UNWRAP_ORS` 53, `MAP_ORS` 40, `UNDERSCORE_NAMED_LETS` 0 and `GLOBAL_STATE` 4.
- gate scripts/gate.sh changed: `--push` added (the quick gate, then the tests) for the pre-push hook; an option that is not `--quick` or `--push` (an empty word among them), or a second option, is now refused where it used to run the full gate. The quick and the full gate run what they ran.
- gate scripts/hooks/pre-push added: new hook. A push to `master` runs the full gate (on a Mac with `FLUX_REQUIRE_GPU=1`), a push of any other ref runs `scripts/gate.sh --push`, and a push that only deletes runs nothing.
- gate scripts/mutants.sh changed: stricter. The one known bug is fixed (a keyboard mode set with no push is now taken off when its command ends), so `known_bugs` is empty; six breaks are no longer excused: three in `read_word` and one in `scroll_to_block`, whose code is gone, and two in `flag_search_matches`, where the check of a cell's column is gone (a point of the grid has a column the grid has) and the other checks now have tests. An empty list is read in a way the bash of macOS accepts.
- gate crates/flux-rules/src/doors/world.rs changed: stricter. `flux-shell/src/fish.rs` no longer asks the system for the user's folders (fish's config is under `XDG_CONFIG_HOME` or `~/.config` on every system), so it is off that list; its reason on the environment list names the new variable.
- gate scripts/mutants.sh changed: stricter. The files of a crate are handed on in a shell list, not printed through a pipe: a write to the pipe was once interrupted, and cargo-mutants was given a `--file` with no name. A crate with no list of files, and an empty name in a list, now stop the run.
- gate scripts/mutants.sh changed: stricter. The new `flux-terminal/src/clipboard.rs` (what an OSC 52 asks) is on the list of files whose breaks are tested.
- gate crates/flux-rules/src/doors/world.rs changed: no rule changed. The reason beside `flux-shell/src/lib.rs` on the environment list now names `PATH` too: a `SHELL` given as a bare name is looked up along it.
- gate scripts/hooks/pre-push changed: looser, by the owner's decision of 2026-12-16. A push to `master` now runs what any push runs (`scripts/gate.sh --push`: the quick gate, then the tests), not the whole gate. Git opens its connection before the hook runs and the whole gate outlasted it on a busy machine (twelve minutes): the gate passed and the push was dropped. The whole gate still runs by hand before a merge and in CI at each push to `master`, which no flag skips.
- gate crates/flux-rules/src/limits.rs changed: stricter. `UNWRAP_ORS` goes from 53 to 51: the settings page no longer falls back with `.unwrap_or(` in two places (the font field while typed in, and the scrollback as a number); nothing was added.
- gate crates/flux-rules/src/edges.rs changed: looser, by one edge. `flux-input` may now depend on `flux-types`, the bottom crate (colors, numbers, small shared types; no window, no GPU, nothing of Flux's beneath it). The editor keeps the cursor's cell when it moves up or down a line, and how many cells wide a character is has one answer, `flux_types::cells`, which the input box is drawn by. The coordinator asked for the edge on 2026-12-16; the owner's rule on dependencies is about packages from outside, and this one is Flux's own.
- gate crates/flux-rules/src/limits.rs changed: stricter. `MAP_ORS` goes from 40 to 39: the two places in `flux-input/src/editor/lines.rs` that walked a count of characters into a line are one function that walks to a cell.
- gate scripts/duplicates.sh changed: stricter. The copied lines allowed in tests go from 163 to 156, as the script asks when the count falls. One copy of 7 lines in the `flux-input` completion tests went (their setup is one helper now); a helper in the app harness's completion tests keeps the tests added there from being new copies.
- gate crates/flux-rules/src/limits.rs changed: stricter. `MAP_ORS` goes from 39 to 34: the completion code this branch rewrote (`flux-input/src/autocomplete.rs`, and the menu's room in `flux-app`) no longer has five of them.
- gate crates/flux-rules/src/edges.rs changed: stricter. `accesskit` joins the names no model crate may have beneath it (rule 2): the app now tells accessibility clients the text on screen through `accesskit` and `accesskit_winit`, and the prefix keeps every `accesskit_*` package (the macOS adapter among them) out of the model.
- gate crates/flux-rules/src/actions.rs changed: looser, by readers. `run_action` was one line under the length limit, and each coming action would have pushed it over. It is now cut by category: it matches only `action.area()` and hands each category's own `Action` to one function, so a new action is one arm in one function and the compiler asks that function alone for it. The six category functions in `app/keyboard.rs` are named as readers in its place; `run_action` reads no variant itself now, so it came off the list. A test pins that a category's own `Action` (`tabs::Action::NewTab`) is read as `Action`, so the split goes past the rule under no other spelling.
- expect shipped crates/flux-app/src/keys.rs [clippy::enum_variant_names] on Scroll in scroll{: the Scroll category's own `Action` takes its four variants' names from `Action` (`ScrollLineUp` and the rest), so all start with `Scroll`. The names cannot be shortened there without the two enums naming one action two ways; the expect is on that one group of the table, which the macro puts on that enum only.
- gate crates/flux-rules/src/actions.rs changed: stricter. Rule 6 reads `Area` as it reads `Action`, and each reader is listed with the one name it may read: `run_action` reads `Area` and no `Action`; the ten other readers read `Action` and no `Area`. So a variant of `Area` read anywhere but in `run_action` is a fault, and so is a variant of `Action` read in `run_action`. Refused besides: either enum under another name (`Area as`, `Area::*`, `Area::{`, as for `Action`), a `type` that names either, and a variant of either under another name (`use …::Area::Tabs as T`), which a file that may build used to let through. This closes the blind spot the split above left: an action's category matched outside `run_action` and handed to a category's function. Scanner tests on the rule's own list show each of these fails, and that each reader may read its own name.
- gate crates/flux-rules/src/actions/tests.rs added: rule 6's tests, moved out of `actions.rs` whole, with the new ones above, so that file stays under the length limit. No test was taken out or loosened; two that judged `Area` by a list made in the test now use the rule's own list.
- gate crates/flux-rules/src/edges.rs changed: looser, by one test edge. `flux-mux` may now use `flux-testlog` in its tests, as `flux-types`, `flux-shell`, `flux-input`, `flux-terminal` and `flux-app` do. The check of the tab groups runs after every change to the tabs and logs the clause that fails (the rules refuse a `debug_assert!` in shipped code); a test reads that line, so a build that skips the check fails. `flux-testlog` is Flux's own and is in no `ships` list.
- gate crates/flux-rules/src/actions.rs changed: looser, by one reader. The new Groups category of the `actions!` table (go to group 1 to 9, next and previous group, new group, move the tab to the next or previous group) is run by `run_group_action` in `app/keyboard.rs`, which `run_action` hands it to as it hands each category to its own function; it is named as a reader of `Action`, as the six others are, and reads no `Area`.
- expect shipped crates/flux-app/src/keys.rs [clippy::enum_variant_names] on Tabs in tabs{: with the go-to-tab actions gone (the digit keys go to the groups now), the four left in the Tabs category's own `Action` (`NewTab`, `CloseTab`, `NextTab`, `PrevTab`) all end in `Tab`. As for Scroll, each is named as the action it stands for, so an action has one name in both enums; the expect is on that one group of the table, which the macro puts on that enum only.
- gate crates/flux-rules/src/doors.rs changed: looser. A fourth file may start a program: `flux-app/src/changes/ask.rs` asks git what has changed, for the Changes page. It runs `git` only, from an argument list, with a time limit and a cap on what it reads, and with the settings that keep a repository's own config from running a program (tested against a repository that tries each). The test is renamed `a_program_is_started_in_four_files`. The reason beside `stopwatch.rs` on the clock's list now says it also times the limit on a program Flux waits on.
- expect shipped crates/flux-app/src/main.rs [dead_code] on mod changes;: the model of the Changes page lands before the page that calls it, so only its tests call it for now. The `expect` is for builds that are not tests, and goes with the change that adds the page.
- gate scripts/gate.sh changed: stricter. It unsets `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_PREFIX` and `GIT_COMMON_DIR` before any step. A hook in a linked worktree sets `GIT_DIR`, `GIT_INDEX_FILE` and `GIT_PREFIX` (measured), and a test that runs git in a scratch folder would act on that worktree's branch. The steps run what they ran.
- gate crates/flux-rules/src/edges.rs changed: the table gains the new crate `flux-changes` (git's output read into values; the parsers moved out of `flux-app/src/changes`), with no edge to any Flux crate in shipped code or tests, and `flux-app` gains the edge to it. It joins the model crates, so nothing with a window or a GPU may be beneath it. The check that `cargo tree` named enough packages beneath a model crate now asks at least one of `flux-types` and `flux-changes` (it asked nothing of `flux-types`; `flux-changes` has `log` alone) and six of the rest, as before.
- gate scripts/mutants.sh changed: stricter. `flux-changes` is a model crate whose every file is mutation-tested, as `flux-types` and the others are.
- gate .github/workflows/mutants.yml changed: stricter. The weekly run has a job for `flux-changes`.
- expect shipped crates/flux-changes/src/diff.rs [clippy::struct_excessive_bools] on pub struct Line{: a line of a diff has four flags, each one way the line as shown differs from git's bytes or from its file's end (bytes that are not UTF-8, a carriage return taken off, no newline at the file's end, cut at 4,096 bytes), and any of them may hold with the others. Four bools say that; a struct grouping some of them would be a shape made only to pass the lint.
- gate crates/flux-rules/src/doors/world.rs changed: looser. A sixth file may read the environment: `flux-app/src/changes/ask.rs` reads the names Flux was started with that begin `GIT_`, never a value (one small function, `inherited_git_names`, and a test that no value leaves it), and takes every name that starts with `GIT_` off the git it runs, but four (`GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, `GIT_CONFIG_NOSYSTEM`, `GIT_CEILING_DIRECTORIES`). A list of names to take off missed `GIT_CONFIG`, `GIT_ALLOW_PROTOCOL` and the `GIT_TRACE_*` files, and would miss the next name git adds. The test's doc says six files.
- gate scripts/duplicates.sh changed: stricter. The copied lines allowed in tests go from 156 to 149, as the script asks when the count falls. The block echo test went with `block_command_at_row` (a double-click on a header now takes the "Re-run block" road), and with it a copy of 7 lines in the `flux-terminal` block tests.
- gate scripts/mutants.sh changed: no rule changed. The break not to be run, `+=` made `*=` in the loop that reads a logical line, names `read_logical_line`: the loop moved there from `logical_line_text`, which now calls it, so a width change can read many lines into one buffer.
- gate scripts/mutants.sh changed: looser, by one hang. `+` made `*` in the `l + 1` that `read_logical_line` returns (the line after the one read) can only make the text hash's walk stand still, as the same break in `logical_line_end` does; it is on the list of hangs beside that one. The text hash now reads its block up to an end line found first, so no other break of its walk hangs: `&&` made `||` in the old two-part bound did, and also changed what was read.
- gate crates/flux-rules/src/doors.rs changed: stricter. `the_quiet_doors_have_one_caller_each`: `.send_setup(` and `.reply(` are each allowed on one named line in shipped code (the setup line in `app/initialize.rs`, the terminal's answers in `app/terminal_events.rs`, `Pane`'s own write in `pane.rs`, and `changes/ask.rs`, whose `reply` is not the pane's). These doors write to a shell and say nothing of the line a block keeps, so a new caller that sends the user's bytes through them would let a block keep a line it did not run.
- gate scripts/mutants.sh changed: looser, by one hang. `+` made `-` in the `l + 1` that `read_logical_line` returns can only make the text hash's walk stand still or go back, never reach its end, as `+` made `*` there does; the two share one entry now. It used to count as caught only because the endless walk logged an error each turn, and the test process was killed for its memory before the time limit (`signal: 9` in the run at e398122); in the run at 6de6194 the time limit came first.
- gate crates/flux-rules/src/doors.rs changed: stricter. `the_quiet_doors_have_one_caller_each` also finds a call by its path, `::send_setup(` and `::reply(` (`Pane::reply(pane, bytes)` passed it), as rule 5's write rule names both spellings. No shipped code calls either by its path; the allowed lines are as they were.
- gate crates/flux-rules/src/doors/tests.rs changed: stricter. A test of the quiet doors' rule on made-up code: a call as a method and by its path is found for each door, and `send` and a longer name are not. No test was taken out or loosened.
- gate crates/flux-rules/src/doors/programs.rs added: stricter. A new rule, `no_program_is_made_in_flux_s_own_process`: no code of Flux's, shipped or test, sets an execute bit in its own process (`from_mode(`, `set_mode(`, `.mode(` or `::mode(` with a number that has one, or with no number the rule can read), but on two named lines whose files nothing runs: a mode git reads in `changes/tests/diff_real.rs`, and a folder in `app/menu_detail.rs`. A test that wrote a program and ran it failed on Linux with "Text file busy" (CI on master at 5077a18): another test's child, started while the file was open for writing, still had it open. Tests now write a program from a child, with `write_program` in `flux-app/src/changes/tests/repo.rs`. With it, a test of the rule on made-up code.
- gate crates/flux-rules/src/doors.rs changed: stricter. It declares the new module `programs`; no door changed.
- gate crates/flux-rules/src/limits.rs changed: stricter. `UNWRAP_ORS` goes from 51 to 50: the test of which block a row is in, in `flux-terminal`, reads a block with no end as one that runs on (`is_none_or`) in the one place that asks it now (`entry_at_row_before`, shared by a header row and any row of a block), and the bar that sticks to the top picks its room by a `match`.
