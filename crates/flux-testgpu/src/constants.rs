// Set by `scripts/check.sh`, so a machine that should have a GPU fails
// when it cannot open one, instead of skipping every pixel test.
pub(crate) const REQUIRE_GPU: &str = "FLUX_REQUIRE_GPU";
