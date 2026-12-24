# flux-testlog

For tests only, as `flux-testgpu` is, ported from
the old Flux's: `logged(|| work())` gives back what the work
returned and what it logged on its thread, and `at` keeps one
level's lines. `logged_by` gives each `Line` with who logged it
(its target, the module it came from), for a test of what one
crate logs while a crate it calls logs too. `logged_here` gives
what the thread that asks has logged so far, for work on a thread
the test did not start: the engine's test of marks asks it in a
shell's wake, which is called on that shell's reading thread.
Asked on a test's own thread inside `logged`, it takes that one's
lines; asked before any `logged` has set the logger, it fails.
Tests running side by
side never see each other's lines. It holds the one exception to
"no globals" (below).
