//! Instanced cell rendering.
//!
//! Renders text as instanced quads:
//! - Static quad vertex buffer (created once, triangle strip, 4 vertices)
//! - Per-glyph instance buffer (position, atlas UV, color)
//! - Single draw call for all visible glyphs

use bytemuck::{Pod, Zeroable};

// `bytes` below is sound where a `usize` is no wider than a `u64`.
// This line fails the build anywhere else.
const _: () = assert!(usize::BITS <= u64::BITS);

/// A size or an offset within a struct, as wgpu takes it. Nothing is
/// lost. (`num::u64_from_usize` cannot be called here: the layouts
/// below are built at compile time.)
const fn bytes(n: usize) -> wgpu::BufferAddress {
    #[expect(
        clippy::as_conversions,
        reason = "a u64 holds every usize: the assert above this function fails the build where it does not"
    )]
    let bytes = n as wgpu::BufferAddress;
    bytes
}

/// A vertex of the unit quad — created once at init, never changes.
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct QuadVertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
}

/// Triangle strip quad: 4 vertices.
///
///   2---3       Winding order for `TriangleStrip`:
///   |\  |       Triangle 1: 0 → 1 → 2
///   | \ |       Triangle 2: 1 → 3 → 2 (implicit from strip)
///   |  \|
///   0---1
pub(crate) const QUAD_VERTICES: &[QuadVertex] = &[
    QuadVertex {
        position: [0.0, 1.0],
        uv: [0.0, 1.0],
    }, // bottom-left
    QuadVertex {
        position: [1.0, 1.0],
        uv: [1.0, 1.0],
    }, // bottom-right
    QuadVertex {
        position: [0.0, 0.0],
        uv: [0.0, 0.0],
    }, // top-left
    QuadVertex {
        position: [1.0, 0.0],
        uv: [1.0, 0.0],
    }, // top-right
];

/// Per-glyph instance data — one per visible glyph on screen.
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct CellInstance {
    /// Screen position of this glyph (pixels, top-left corner)
    pub position: [f32; 2],
    /// Size of this glyph in pixels [width, height]
    pub size: [f32; 2],
    /// Atlas UV region: [u, v, width, height] (normalized 0-1)
    pub glyph_uv: [f32; 4],
    /// Foreground color RGBA (0.0-1.0)
    pub fg_color: [f32; 4],
    /// Background color RGBA (0.0-1.0)
    pub bg_color: [f32; 4],
    /// A drawn shape instead of a glyph: corner radius, border width
    /// and shadow blur, in pixels. All zero is a plain cell. See
    /// `ui::kit`. The fourth is 1 for a glyph with colors of its own
    /// (an emoji), which is drawn in those and not in `fg_color`.
    pub shape: [f32; 4],
}

impl QuadVertex {
    /// Where each field is, for the shader. A named constant: a list
    /// built inside the function would not outlive it.
    const ATTRIBUTES: &[wgpu::VertexAttribute] = &[
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: bytes(std::mem::offset_of!(Self, position)),
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: bytes(std::mem::offset_of!(Self, uv)),
            shader_location: 1,
        },
    ];

    pub(super) const fn buffer_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: bytes(size_of::<Self>()),
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: Self::ATTRIBUTES,
        }
    }
}

impl CellInstance {
    /// Where each field is, for the shader. A named constant: a list
    /// built inside the function would not outlive it.
    const ATTRIBUTES: &[wgpu::VertexAttribute] = &[
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: bytes(std::mem::offset_of!(Self, position)),
            shader_location: 2,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: bytes(std::mem::offset_of!(Self, size)),
            shader_location: 3,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: bytes(std::mem::offset_of!(Self, glyph_uv)),
            shader_location: 4,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: bytes(std::mem::offset_of!(Self, fg_color)),
            shader_location: 5,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: bytes(std::mem::offset_of!(Self, bg_color)),
            shader_location: 6,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: bytes(std::mem::offset_of!(Self, shape)),
            shader_location: 7,
        },
    ];

    /// A plain box of one color: no glyph, no shape.
    #[inline]
    pub(crate) const fn solid(
        position: [f32; 2],
        size: [f32; 2],
        color: flux_types::Color,
    ) -> Self {
        let rgba = [color.r, color.g, color.b, color.a];
        Self {
            position,
            size,
            glyph_uv: [0.0; 4],
            fg_color: rgba,
            bg_color: rgba,
            shape: [0.0; 4],
        }
    }

    pub(crate) const fn buffer_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: bytes(size_of::<Self>()),
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: Self::ATTRIBUTES,
        }
    }
}
