# flux-testgpu

For pixel tests only, a `[dev-dependencies]` entry
and nothing else: `or_skip` runs a test where a GPU opens, skips it
where none does, and fails it where none does and
`FLUX_REQUIRE_GPU=1`.
