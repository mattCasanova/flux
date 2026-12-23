// Set by `scripts/check.sh`, so a machine that should open a PTY
// fails when it cannot, instead of skipping every test that needs
// one.
pub(crate) const REQUIRE_PTY: &str = "FLUX_REQUIRE_PTY";
