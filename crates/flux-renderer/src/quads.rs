use flux_math::num::f32_from_f64;
use flux_math::{Rect, Scale};

use crate::atlas::Uv;
use crate::constants::{MIN_QUADS, QUAD_FRAGMENT_ENTRY, QUAD_VERTEX_ENTRY, QUADS_LABEL};
use crate::draw_list::Outline;
use flux_types::Color;

const QUAD_BYTES: usize = size_of::<[f32; 24]>();
#[expect(clippy::as_conversions, reason = "96 bytes fit a u64")]
const QUAD_STRIDE: wgpu::BufferAddress = QUAD_BYTES as wgpu::BufferAddress;
const QUAD_ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
    5 => Float32x4,
];

// An area of the frame, its edges in pixels from the top left: the
// renderer's own, as only it and the window meet pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PixelRect {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

impl PixelRect {
    // Each edge on the nearest whole pixel. Rounding the edges, not the
    // size, keeps two rects that touch in points touching in pixels.
    pub(crate) fn from_points(rect: Rect, scale: Scale) -> Self {
        let edge = |points: f32| scale.pixels(points).round();
        Self {
            left: edge(rect.origin.x),
            top: edge(rect.origin.y),
            right: edge(rect.right()),
            bottom: edge(rect.bottom()),
        }
    }
}

// A box's round corners and the border just inside its edge, in
// pixels, as the old Flux's shader drew them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    pub(crate) radius: f32,
    pub(crate) border: f32,
    pub(crate) border_color: Color,
}

impl Shape {
    pub(crate) const SQUARE: Self = Self {
        radius: 0.0,
        border: 0.0,
        border_color: Color::new(0.0, 0.0, 0.0, 0.0),
    };

    // Not on whole pixels: the shader fades a corner's edge across
    // one, so half a pixel of radius is still drawn.
    pub(crate) fn from_points(radius: f32, outline: Option<Outline>, scale: Scale) -> Self {
        Self {
            radius: scale.pixels(radius).max(0.0),
            border: outline.map_or(0.0, |outline| scale.pixels(outline.width).max(0.0)),
            border_color: outline.map_or(Self::SQUARE.border_color, |outline| outline.color),
        }
    }
}

// A rect, a glyph or an icon, as the GPU draws it: an area of the
// frame, where it samples the atlas, its color, and its shape if it
// is a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Quad {
    pub(crate) area: PixelRect,
    pub(crate) uv: Uv,
    pub(crate) color: Color,
    pub(crate) own_colors: bool,
    pub(crate) shape: Shape,
}

#[derive(Debug)]
pub(crate) struct Quads {
    pipeline: wgpu::RenderPipeline,
    atlas: wgpu::BindGroup,
    buffer: wgpu::Buffer,
    count: u32,
}

impl Quads {
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        atlas: &wgpu::TextureView,
    ) -> Self {
        let layout = atlas_layout(device);
        Self {
            pipeline: pipeline(device, format, &layout),
            atlas: atlas_group(device, &layout, atlas),
            buffer: buffer(device, MIN_QUADS * QUAD_STRIDE),
            count: 0,
        }
    }

    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        quads: &[Quad],
        surface: &wgpu::SurfaceConfiguration,
    ) {
        let bytes = instance_bytes(quads, surface.width, surface.height);
        let (Ok(count), Ok(needed)) = (u32::try_from(quads.len()), u64::try_from(bytes.len()))
        else {
            log::error!("too many rects and glyphs to draw: {}", quads.len());
            self.count = 0;
            return;
        };
        if needed > self.buffer.size() {
            self.buffer = buffer(device, needed.next_power_of_two());
        }
        if count > 0 {
            queue.write_buffer(&self.buffer, 0, &bytes);
        }
        self.count = count;
    }

    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.atlas, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..4, 0..self.count);
    }
}

fn atlas_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(QUADS_LABEL),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

fn atlas_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    atlas: &wgpu::TextureView,
) -> wgpu::BindGroup {
    // Nearest: a glyph is drawn pixel for pixel, at the size it was
    // rasterized, so nothing is to be blended between pixels.
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(QUADS_LABEL),
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(QUADS_LABEL),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(atlas),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    })
}

fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    atlas: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/quad.wgsl"));
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(QUADS_LABEL),
        bind_group_layouts: &[Some(atlas)],
        immediate_size: 0,
    });
    let quad_layout = wgpu::VertexBufferLayout {
        array_stride: QUAD_STRIDE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &QUAD_ATTRIBUTES,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(QUADS_LABEL),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some(QUAD_VERTEX_ENTRY),
            buffers: &[quad_layout],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(QUAD_FRAGMENT_ENTRY),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(QUADS_LABEL),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

// WebGPU reads a buffer as little-endian, whatever the machine is.
fn instance_bytes(quads: &[Quad], width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(quads.len() * QUAD_BYTES);
    for quad in quads {
        let [left, top, right, bottom] = clip_corners(quad.area, width, height);
        let Uv {
            left: u_left,
            top: v_top,
            right: u_right,
            bottom: v_bottom,
        } = quad.uv;
        let Color { r, g, b, a } = quad.color;
        let kind = if quad.own_colors { 1.0 } else { 0.0 };
        let Shape {
            radius,
            border,
            border_color,
        } = quad.shape;
        let quad_width = quad.area.right - quad.area.left;
        let quad_height = quad.area.bottom - quad.area.top;
        for value in [
            left,
            top,
            right,
            bottom,
            u_left,
            v_top,
            u_right,
            v_bottom,
            r,
            g,
            b,
            a,
            kind,
            radius,
            border,
            0.0,
            quad_width,
            quad_height,
            0.0,
            0.0,
            border_color.r,
            border_color.g,
            border_color.b,
            border_color.a,
        ] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes
}

// The GPU's clip space runs from -1 to 1 on each axis, with y up.
fn clip_corners(area: PixelRect, width: u32, height: u32) -> [f32; 4] {
    let width = f64::from(width);
    let height = f64::from(height);
    let x = |pixels: f32| f32_from_f64(f64::from(pixels) / width * 2.0 - 1.0);
    let y = |pixels: f32| f32_from_f64(1.0 - f64::from(pixels) / height * 2.0);
    [x(area.left), y(area.top), x(area.right), y(area.bottom)]
}

#[cfg(test)]
mod tests {
    use flux_math::{Rect, Scale};

    use super::{PixelRect, Quad, Shape, clip_corners, instance_bytes};
    use crate::atlas::Uv;
    use crate::draw_list::Outline;
    use flux_types::Color;

    const WHOLE: PixelRect = PixelRect {
        left: 0.0,
        top: 0.0,
        right: 800.0,
        bottom: 600.0,
    };

    #[test]
    fn a_rect_in_points_is_twice_the_pixels_on_retina() {
        let rect = Rect::new(10.0, 20.0, 30.0, 40.0);
        let area = PixelRect::from_points(rect, Scale(2.0));
        assert_eq!(
            area,
            PixelRect {
                left: 20.0,
                top: 40.0,
                right: 80.0,
                bottom: 120.0,
            }
        );
    }

    #[test]
    fn each_edge_lands_on_the_nearest_whole_pixel() {
        let rect = Rect::new(0.3, 0.0, 10.0, 0.4);
        let area = PixelRect::from_points(rect, Scale(1.0));
        assert_eq!((area.left, area.right, area.bottom), (0.0, 10.0, 0.0));
    }

    #[test]
    fn rects_that_touch_in_points_touch_in_pixels() {
        let between = Scale(1.5);
        let left = PixelRect::from_points(Rect::new(0.0, 0.0, 10.3, 5.0), between);
        let right = PixelRect::from_points(Rect::new(10.3, 0.0, 10.0, 5.0), between);
        assert_eq!(left.right, right.left);
    }

    #[test]
    fn the_whole_window_is_the_whole_clip_space() {
        assert_eq!(clip_corners(WHOLE, 800, 600), [-1.0, 1.0, 1.0, -1.0]);
    }

    #[test]
    fn the_top_left_quarter_ends_at_the_centre() {
        let quarter = PixelRect {
            right: 400.0,
            bottom: 300.0,
            ..WHOLE
        };
        assert_eq!(clip_corners(quarter, 800, 600), [-1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_shape_in_points_is_twice_the_pixels_on_retina() {
        let outline = Outline {
            width: 1.0,
            color: Color::WHITE,
        };
        assert_eq!(
            Shape::from_points(4.0, Some(outline), Scale(2.0)),
            Shape {
                radius: 8.0,
                border: 2.0,
                border_color: Color::WHITE,
            }
        );
    }

    #[test]
    fn a_box_with_no_radius_and_no_outline_is_square() {
        assert_eq!(Shape::from_points(0.0, None, Scale(2.0)), Shape::SQUARE);
        assert_eq!(Shape::from_points(-3.0, None, Scale(1.0)), Shape::SQUARE);
    }

    #[test]
    fn each_quad_is_corners_atlas_color_kind_size_and_border_in_little_endian() {
        let quad = Quad {
            area: WHOLE,
            uv: Uv {
                left: 0.125,
                top: 0.25,
                right: 0.375,
                bottom: 0.5,
            },
            color: Color::new(0.25, 0.5, 0.75, 1.0),
            own_colors: true,
            shape: Shape {
                radius: 4.0,
                border: 1.5,
                border_color: Color::new(0.1, 0.2, 0.3, 0.4),
            },
        };
        let bytes = instance_bytes(&[quad, quad], 800, 600);
        assert_eq!(bytes.len(), 192);
        let (chunks, _) = bytes.as_chunks::<4>();
        let floats: Vec<f32> = chunks
            .iter()
            .map(|chunk| f32::from_le_bytes(*chunk))
            .collect();
        let one = [
            -1.0, 1.0, 1.0, -1.0, 0.125, 0.25, 0.375, 0.5, 0.25, 0.5, 0.75, 1.0, 1.0, 4.0, 1.5,
            0.0, 800.0, 600.0, 0.0, 0.0, 0.1, 0.2, 0.3, 0.4,
        ];
        assert_eq!(floats, [one, one].concat());
    }

    #[test]
    fn nothing_to_draw_is_no_bytes() {
        assert_eq!(instance_bytes(&[], 800, 600), Vec::<u8>::new());
    }
}
