//! How the window's surface is set up. Taken from the old renderer's
//! `core/gpu.rs`.

use crate::constants::{MAX_FRAME_LATENCY, PRESENT_MODE};
use crate::error::RenderError;

/// How to set up `surface` to draw at `width` by `height` pixels.
pub(crate) fn config(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
    width: u32,
    height: u32,
) -> Result<wgpu::SurfaceConfiguration, RenderError> {
    // Both lists are empty when the GPU cannot draw to the window.
    let caps = surface.get_capabilities(adapter);
    let format = pick_format(&caps.formats).ok_or(RenderError::NoFormat)?;
    let alpha_mode = caps
        .alpha_modes
        .first()
        .copied()
        .ok_or(RenderError::NoAlphaMode)?;
    Ok(wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: width.max(1),
        height: height.max(1),
        present_mode: PRESENT_MODE,
        alpha_mode,
        view_formats: vec![],
        desired_maximum_frame_latency: MAX_FRAME_LATENCY,
    })
}

/// The pixel format to draw in: the first that leaves colors as they
/// are, or else the first on offer. Flux's colors are sRGB already; a
/// format that converts them to sRGB again washes them out.
fn pick_format(offered: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    offered
        .iter()
        .find(|format| !format.is_srgb())
        .or_else(|| offered.first())
        .copied()
}

#[cfg(test)]
mod tests {
    use wgpu::TextureFormat;

    use super::pick_format;

    #[test]
    fn a_format_that_leaves_colors_alone_wins() {
        let offered = [TextureFormat::Bgra8UnormSrgb, TextureFormat::Bgra8Unorm];
        assert_eq!(pick_format(&offered), Some(TextureFormat::Bgra8Unorm));
    }

    #[test]
    fn an_srgb_format_is_taken_when_it_is_all_there_is() {
        let offered = [TextureFormat::Rgba8UnormSrgb];
        assert_eq!(pick_format(&offered), Some(TextureFormat::Rgba8UnormSrgb));
    }

    #[test]
    fn nothing_on_offer_is_no_format() {
        assert_eq!(pick_format(&[]), None);
    }
}
