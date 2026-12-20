// While a window is dragged to a new size, macOS gives it the size at
// once and stretches the last frame shown to fit until the next one
// comes, so everything drawn shakes. With this on, a frame goes up in
// the same step as the window's new size, and none is ever stretched.
// A frame then waits for the system's step, so it is on only while
// the window changes size. wgpu has no setting for it: the Metal
// layer is reached through its backend, and wgpu reads the layer's
// answer each time it takes a frame.
#[expect(
    unsafe_code,
    reason = "wgpu gives the Metal layer only through as_hal, which is unsafe; Matt's yes, 2026-12-20, for this one place"
)]
pub(crate) fn present_with_the_window(surface: &wgpu::Surface<'_>, on: bool) {
    // SAFETY: as_hal asks that the surface it lends is not destroyed
    // and that wgpu-hal's own rules are kept. Nothing is destroyed or
    // drawn here: one property of the layer is set, and the loan ends
    // with this function.
    let metal = unsafe { surface.as_hal::<wgpu::hal::api::Metal>() };
    let Some(metal) = metal else {
        log::warn!("the window's surface is not Metal's: a resize may show a stretched frame");
        return;
    };
    metal.render_layer().lock().setPresentsWithTransaction(on);
}
