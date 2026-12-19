use crate::constants::{MIN_QUADS, QUAD_FRAGMENT_ENTRY, QUAD_VERTEX_ENTRY, QUADS_LABEL};
use crate::draw_list::{DrawList, Quad, Rect};

const QUAD_BYTES: usize = size_of::<[f32; 8]>();
#[expect(clippy::as_conversions, reason = "32 bytes fit a u64")]
const QUAD_STRIDE: wgpu::BufferAddress = QUAD_BYTES as wgpu::BufferAddress;
const QUAD_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];

#[derive(Debug)]
pub(crate) struct Quads {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    count: u32,
}

impl Quads {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            pipeline: pipeline(device, format),
            buffer: buffer(device, MIN_QUADS * QUAD_STRIDE),
            count: 0,
        }
    }

    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &DrawList,
        surface: &wgpu::SurfaceConfiguration,
    ) {
        let quads = list.quads();
        let bytes = instance_bytes(quads, surface.width, surface.height);
        let (Ok(count), Ok(needed)) = (u32::try_from(quads.len()), u64::try_from(bytes.len()))
        else {
            log::error!("too many rectangles to draw: {}", quads.len());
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
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..4, 0..self.count);
    }
}

fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/quad.wgsl"));
    let quad_layout = wgpu::VertexBufferLayout {
        array_stride: QUAD_STRIDE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &QUAD_ATTRIBUTES,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(QUADS_LABEL),
        layout: None,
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
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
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
        let [left, top, right, bottom] = clip_corners(quad.rect, width, height);
        let color = quad.color;
        for value in [left, top, right, bottom, color.r, color.g, color.b, color.a] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes
}

// The GPU's clip space runs from -1 to 1 on each axis, with y up.
fn clip_corners(rect: Rect, width: u32, height: u32) -> [f32; 4] {
    let width = f64::from(width);
    let height = f64::from(height);
    let x = |pixels: f32| to_gpu(f64::from(pixels) / width * 2.0 - 1.0);
    let y = |pixels: f32| to_gpu(1.0 - f64::from(pixels) / height * 2.0);
    [
        x(rect.x),
        y(rect.y),
        x(rect.x + rect.width),
        y(rect.y + rect.height),
    ]
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "the GPU takes f32; a clip-space value is between -1 and 1"
)]
const fn to_gpu(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use super::{clip_corners, instance_bytes};
    use crate::color::Color;
    use crate::draw_list::{Quad, Rect};

    #[test]
    fn the_whole_window_is_the_whole_clip_space() {
        let corners = clip_corners(Rect::new(0.0, 0.0, 800.0, 600.0), 800, 600);
        assert_eq!(corners, [-1.0, 1.0, 1.0, -1.0]);
    }

    #[test]
    fn the_top_left_quarter_ends_at_the_centre() {
        let corners = clip_corners(Rect::new(0.0, 0.0, 400.0, 300.0), 800, 600);
        assert_eq!(corners, [-1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn each_rect_is_its_corners_then_its_color_in_little_endian() {
        let quad = Quad {
            rect: Rect::new(0.0, 0.0, 800.0, 600.0),
            color: Color::new(0.25, 0.5, 0.75, 1.0),
        };
        let bytes = instance_bytes(&[quad, quad], 800, 600);
        assert_eq!(bytes.len(), 64);
        let (chunks, _) = bytes.as_chunks::<4>();
        let floats: Vec<f32> = chunks
            .iter()
            .map(|chunk| f32::from_le_bytes(*chunk))
            .collect();
        let one = [-1.0, 1.0, 1.0, -1.0, 0.25, 0.5, 0.75, 1.0];
        assert_eq!(floats, [one, one].concat());
    }

    #[test]
    fn no_rects_is_no_bytes() {
        assert_eq!(instance_bytes(&[], 800, 600), Vec::<u8>::new());
    }
}
