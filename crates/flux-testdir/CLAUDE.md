# flux-testdir

For tests only, as `flux-testgpu` is, ported from
the old Flux's test harness: a `Scratch` folder for one test's
files, made empty (with the files asked for) and removed when it is
dropped, so a test that fails leaves nothing behind. Any test that
needs files on disk uses it; none makes its own folder. A test
names its folder, or `Scratch::for_this_test` names it for the test
that asks (the test runner names each test's thread for the test),
for a helper that many tests call. That is one folder a test: a
test that needs two at once names them.
