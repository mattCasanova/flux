use etagere::{BucketedAtlasAllocator, size2};
use flux_math::num::f32_from_f64;

use crate::constants::{ATLAS_LABEL, ATLAS_SIZE, BYTES_PER_PIXEL, GLYPH_PADDING};

// Where a quad samples the atlas, from 0 to 1 across the texture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Uv {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

// One texture holds every glyph drawn so far, four bytes a pixel: a
// glyph in the text's color as white with its coverage as alpha, a
// color glyph (an emoji) in its own colors (`pixels.rs`). A rect
// samples one white pixel, so rects and glyphs share one pipeline and
// one draw, in the order they were added.
pub(crate) struct Atlas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    allocator: BucketedAtlasAllocator,
    white: Uv,
    full_said: bool,
}

impl std::fmt::Debug for Atlas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Atlas")
            .field("white", &self.white)
            .field("full_said", &self.full_said)
            .finish_non_exhaustive()
    }
}

impl Atlas {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(ATLAS_LABEL),
            size: wgpu::Extent3d {
                width: u32::from(ATLAS_SIZE),
                height: u32::from(ATLAS_SIZE),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let side = i32::from(ATLAS_SIZE);
        let mut atlas = Self {
            texture,
            view,
            allocator: BucketedAtlasAllocator::new(size2(side, side)),
            white: Uv::default(),
            full_said: false,
        };
        match atlas.add(queue, 1, 1, &[u8::MAX; 4]) {
            // A point, not an area: every pixel of a rect samples the
            // middle of the one white pixel.
            Some(pixel) => {
                let middle_x = f32::midpoint(pixel.left, pixel.right);
                let middle_y = f32::midpoint(pixel.top, pixel.bottom);
                atlas.white = Uv {
                    left: middle_x,
                    top: middle_y,
                    right: middle_x,
                    bottom: middle_y,
                };
            }
            None => log::error!("an empty atlas had no room for one pixel: rects will be clear"),
        }
        atlas
    }

    pub(crate) const fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub(crate) const fn white(&self) -> Uv {
        self.white
    }

    // None once the atlas is full: said in the log once, since every
    // glyph after it fails the same way.
    pub(crate) fn add(
        &mut self,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Option<Uv> {
        let (Ok(wide), Ok(tall)) = (i32::try_from(width), i32::try_from(height)) else {
            log::error!("a {width}x{height} glyph is too big for the atlas");
            return None;
        };
        let padded = size2(wide + 2_i32 * GLYPH_PADDING, tall + 2_i32 * GLYPH_PADDING);
        let Some(allocation) = self.allocator.allocate(padded) else {
            if !std::mem::replace(&mut self.full_said, true) {
                log::error!(
                    "the glyph atlas ({ATLAS_SIZE} pixels a side) is full: glyphs not drawn \
                     before will be missing"
                );
            }
            return None;
        };
        let corner = allocation.rectangle.min;
        let (Ok(x), Ok(y)) = (
            u32::try_from(corner.x + GLYPH_PADDING),
            u32::try_from(corner.y + GLYPH_PADDING),
        ) else {
            log::error!("the atlas gave a place off its own edge: {corner:?}");
            return None;
        };
        self.upload(queue, (x, y), (width, height), pixels);
        Some(uv(x, y, width, height))
    }

    fn upload(&self, queue: &wgpu::Queue, at: (u32, u32), size: (u32, u32), pixels: &[u8]) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: at.0,
                    y: at.1,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.0 * BYTES_PER_PIXEL),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
    }
}

fn uv(x: u32, y: u32, width: u32, height: u32) -> Uv {
    let side = f64::from(ATLAS_SIZE);
    let across = |pixels: u32| f32_from_f64(f64::from(pixels) / side);
    Uv {
        left: across(x),
        top: across(y),
        right: across(x + width),
        bottom: across(y + height),
    }
}

#[cfg(test)]
mod tests {
    use super::{Uv, uv};

    #[test]
    fn a_region_is_its_edges_as_parts_of_the_atlas() {
        assert_eq!(
            uv(0, 1024, 1024, 512),
            Uv {
                left: 0.0,
                top: 0.5,
                right: 0.5,
                bottom: 0.75,
            }
        );
    }

    #[test]
    fn the_far_edge_of_the_atlas_is_one() {
        assert_eq!(uv(2047, 2047, 1, 1).right, 1.0);
    }
}
