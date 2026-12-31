use flux_color::Color;
use flux_math::num::f32_from_f64;

use crate::atlas::Uv;
use crate::constants::{
    MIN_QUADS, QUAD_FRAGMENT_ENTRY, QUAD_VERTEX_ENTRY, QUADS_LABEL, WRITTEN_IN_PLACE,
};
use crate::quad::{PixelRect, Quad, Shape};

const QUAD_BYTES: usize = size_of::<[f32; 28]>();
#[expect(clippy::as_conversions, reason = "112 bytes fit a u64")]
const QUAD_STRIDE: wgpu::BufferAddress = QUAD_BYTES as wgpu::BufferAddress;
const QUAD_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
    5 => Float32x4,
    6 => Float32x4,
];

#[derive(Debug)]
pub(crate) struct Quads {
    pipeline: wgpu::RenderPipeline,
    atlas: wgpu::BindGroup,
    writes: Writes,
}

// Some quads where the GPU reads them, and how many.
#[derive(Debug)]
pub(crate) struct Written {
    buffer: wgpu::Buffer,
    count: u32,
}

// How a frame's rects reach the GPU.
//
// Handed to wgpu's queue, they go into a buffer of its own and are
// copied from there on the GPU. A Mac's GPU driver keeps a pool for
// such copies and counts it against the app for a second after each:
// 40 MB on an M4, 165 MB on an M4 Max, measured with nothing but one
// copy (`metal-probe.swift`, in the workspace). Written into a buffer
// that is made for the frame, they are where the GPU reads them and
// nothing is copied. Flux drawing held 149 MB one way and 109 MB the
// other on the M4, and ran a flood in the same time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writes {
    InPlace,
    ThroughACopy,
}

impl Writes {
    fn of(device: &wgpu::Device) -> Self {
        if device.features().contains(WRITTEN_IN_PLACE) {
            Self::InPlace
        } else {
            Self::ThroughACopy
        }
    }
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
            writes: Writes::of(device),
        }
    }

    // The quads of one run of a list, written for the GPU. `before` is
    // what the run was written into last, used again where that spares
    // making a buffer. None where there is nothing to draw.
    pub(crate) fn written(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        quads: &[Quad],
        surface: &wgpu::SurfaceConfiguration,
        before: Option<Written>,
    ) -> Option<Written> {
        let bytes = instance_bytes(quads, surface.width, surface.height);
        let (Ok(count), Ok(needed)) = (u32::try_from(quads.len()), u64::try_from(bytes.len()))
        else {
            log::error!("too many rects and glyphs to draw: {}", quads.len());
            return None;
        };
        if count == 0 {
            return None;
        }
        let buffer = match (self.writes, before) {
            (Writes::InPlace, _) => holding(device, &bytes, needed),
            (Writes::ThroughACopy, Some(was)) if was.buffer.size() >= needed => {
                queue.write_buffer(&was.buffer, 0, &bytes);
                was.buffer
            }
            (Writes::ThroughACopy, _) => {
                let size = needed.next_power_of_two().max(MIN_QUADS * QUAD_STRIDE);
                let made = buffer(device, size);
                queue.write_buffer(&made, 0, &bytes);
                made
            }
        };
        Some(Written { buffer, count })
    }

    // Each run in the list's order, a call each: a later one covers an
    // earlier, as a later quad of one run does.
    pub(crate) fn draw<'w>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        runs: impl Iterator<Item = &'w Written>,
    ) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.atlas, &[]);
        for run in runs {
            pass.set_vertex_buffer(0, run.buffer.slice(..));
            pass.draw(0..4, 0..run.count);
        }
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

// A buffer made holding `bytes`, which are `size` long. wgpu hands
// its memory over to be written before the GPU is told of it, so
// nothing waits for a frame the GPU still draws: the buffer of the
// frame before is let go, and wgpu keeps it until that frame is done.
fn holding(device: &wgpu::Device, bytes: &[u8], size: u64) -> wgpu::Buffer {
    let made = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(QUADS_LABEL),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::MAP_WRITE,
        mapped_at_creation: true,
    });
    made.get_mapped_range_mut(..).copy_from_slice(bytes);
    made.unmap();
    made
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
        let (kind, [first, second]) = quad.paint.for_the_shader();
        let Shape {
            radius,
            border,
            border_color,
            blur,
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
            blur,
            quad_width,
            quad_height,
            first,
            second,
            border_color.r,
            border_color.g,
            border_color.b,
            border_color.a,
            quad.clip.left,
            quad.clip.top,
            quad.clip.right,
            quad.clip.bottom,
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
    use flux_color::Color;

    use super::{Quads, Writes, Written, clip_corners, instance_bytes};
    use crate::atlas::{Atlas, Uv};
    use crate::constants::WRITTEN_IN_PLACE;
    use crate::quad::{Paint, PixelRect, Quad, Shape};
    use crate::{gpu, surface};

    const WHOLE: PixelRect = PixelRect {
        left: 0.0,
        top: 0.0,
        right: 800.0,
        bottom: 600.0,
    };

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
    fn each_quad_is_corners_atlas_color_kind_blur_size_border_and_clip_in_little_endian() {
        let quad = Quad {
            area: WHOLE,
            uv: Uv {
                left: 0.125,
                top: 0.25,
                right: 0.375,
                bottom: 0.5,
            },
            color: Color::new(0.25, 0.5, 0.75, 1.0),
            paint: Paint::Own,
            shape: Shape {
                radius: 4.0,
                border: 1.5,
                border_color: Color::new(0.1, 0.2, 0.3, 0.4),
                blur: 2.5,
            },
            clip: PixelRect {
                left: 10.0,
                top: 20.0,
                right: 300.0,
                bottom: 400.0,
            },
        };
        let bytes = instance_bytes(&[quad, quad], 800, 600);
        assert_eq!(bytes.len(), 224);
        let (chunks, _) = bytes.as_chunks::<4>();
        let floats: Vec<f32> = chunks
            .iter()
            .map(|chunk| f32::from_le_bytes(*chunk))
            .collect();
        let one = [
            -1.0, 1.0, 1.0, -1.0, 0.125, 0.25, 0.375, 0.5, 0.25, 0.5, 0.75, 1.0, 1.0, 4.0, 1.5,
            2.5, 800.0, 600.0, 0.0, 0.0, 0.1, 0.2, 0.3, 0.4, 10.0, 20.0, 300.0, 400.0,
        ];
        assert_eq!(floats, [one, one].concat());
    }

    // What a quad is goes as the first of its four numbers of kind,
    // and its two measures after its width and its height.
    #[test]
    fn a_line_that_is_not_whole_goes_as_its_number_and_its_two_measures() {
        let floats = |paint| -> Vec<f32> {
            let quad = Quad {
                area: WHOLE,
                uv: Uv::default(),
                color: Color::WHITE,
                paint,
                shape: Shape::SQUARE,
                clip: PixelRect::EVERYWHERE,
            };
            let bytes = instance_bytes(&[quad], 800, 600);
            let (chunks, _) = bytes.as_chunks::<4>();
            [12, 18, 19]
                .into_iter()
                .filter_map(|at: usize| chunks.get(at))
                .map(|chunk| f32::from_le_bytes(*chunk))
                .collect()
        };
        assert_eq!(floats(Paint::Tinted), [0.0, 0.0, 0.0]);
        assert_eq!(floats(Paint::Own), [1.0, 0.0, 0.0]);
        let wave = Paint::Wave {
            period: 16.0,
            thick: 2.0,
        };
        assert_eq!(floats(wave), [2.0, 16.0, 2.0]);
        let pieces = Paint::Pieces {
            beat: 4.0,
            from: 3.0,
        };
        assert_eq!(floats(pieces), [3.0, 4.0, 3.0]);
    }

    // A run is the one call `draw` makes for it, of as many instances as
    // were counted: quads with a clip, with another and with none are
    // counted together, in one buffer.
    #[test]
    fn quads_with_clips_and_with_none_are_one_run_of_instances() {
        let Some((_, device, queue)) = flux_testgpu::or_skip(gpu::open(&gpu::instance(), None))
        else {
            return;
        };
        let atlas = Atlas::new(&device, &queue);
        let config = surface::offscreen_config(800, 600);
        let plain = Quad {
            area: WHOLE,
            uv: atlas.white(),
            color: Color::WHITE,
            paint: Paint::Tinted,
            shape: Shape::SQUARE,
            clip: PixelRect::EVERYWHERE,
        };
        let clipped = Quad {
            clip: PixelRect {
                right: 400.0,
                ..WHOLE
            },
            ..plain
        };
        let clipped_elsewhere = Quad {
            clip: PixelRect {
                top: 300.0,
                ..WHOLE
            },
            ..plain
        };
        let all = [plain, clipped, clipped_elsewhere, plain];
        // Each way of writing them that this GPU has. A `Quads` keeps
        // to one way, so each has its own.
        for writes in [Writes::of(&device), Writes::ThroughACopy] {
            let mut quads = Quads::new(&device, config.format, atlas.view());
            quads.writes = writes;
            let gpu = (&device, &queue);
            let count = |written: &Option<Written>| written.as_ref().map(|run| run.count);
            let first = quads.written(gpu, &all, &config, None);
            assert_eq!(count(&first), Some(4));
            // More than the buffer first holds, and then none.
            let more = quads.written(gpu, &[plain; 100], &config, first);
            assert_eq!(count(&more), Some(100));
            let fewer = quads.written(gpu, &[plain; 2], &config, more);
            assert_eq!(count(&fewer), Some(2));
            assert_eq!(count(&quads.written(gpu, &[], &config, fewer)), None);
        }
    }

    // The device must be asked for leave to write in place, or the
    // rects go through a copy and nothing says so.
    #[test]
    fn rects_are_written_in_place_where_the_gpu_shares_the_machines_memory() {
        let Some((adapter, device, _)) = flux_testgpu::or_skip(gpu::open(&gpu::instance(), None))
        else {
            return;
        };
        let shares = adapter.get_info().device_type == wgpu::DeviceType::IntegratedGpu
            && adapter.features().contains(WRITTEN_IN_PLACE);
        assert_eq!(Writes::of(&device) == Writes::InPlace, shares);
    }

    #[test]
    fn nothing_to_draw_is_no_bytes() {
        assert_eq!(instance_bytes(&[], 800, 600), Vec::<u8>::new());
    }
}
