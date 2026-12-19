use crate::constants::{MAX_FRAME_LATENCY, OFFSCREEN_FORMAT, PRESENT_MODE};
use crate::error::RenderError;

pub(crate) fn config(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
    width: u32,
    height: u32,
) -> Result<wgpu::SurfaceConfiguration, RenderError> {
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

pub(crate) fn offscreen_config(width: u32, height: u32) -> wgpu::SurfaceConfiguration {
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: OFFSCREEN_FORMAT,
        width: width.max(1),
        height: height.max(1),
        present_mode: PRESENT_MODE,
        alpha_mode: wgpu::CompositeAlphaMode::Opaque,
        view_formats: vec![],
        desired_maximum_frame_latency: MAX_FRAME_LATENCY,
    }
}

// Flux's colors are sRGB already; a format that converts them to sRGB
// again washes them out.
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

    use super::{offscreen_config, pick_format};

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

    #[test]
    fn an_offscreen_frame_is_never_zero_wide() {
        let config = offscreen_config(0, 40);
        assert_eq!((config.width, config.height), (1, 40));
        assert_eq!(config.format, TextureFormat::Rgba8Unorm);
    }
}
