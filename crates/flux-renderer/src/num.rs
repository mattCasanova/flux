const _: () = assert!(usize::BITS >= u32::BITS);

#[expect(
    clippy::as_conversions,
    reason = "the assert above fails the build where a usize cannot hold every u32"
)]
pub(crate) const fn usize_from_u32(value: u32) -> usize {
    value as usize
}
