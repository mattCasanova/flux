// One instance per rect or glyph, its corners already in clip space.
struct Quad {
    @location(0) corners: vec4<f32>, // left, top, right, bottom
    @location(1) uv: vec4<f32>,      // left, top, right, bottom, in the atlas
    @location(2) color: vec4<f32>,
    @location(3) kind: vec4<f32>,    // x: 1 for a glyph with colors of its own
};

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) own_colors: f32,
};

@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var atlas_sampler: sampler;

// Four vertices make a triangle strip: (left, top), (right, top),
// (left, bottom), (right, bottom).
@vertex
fn vs_main(@builtin(vertex_index) corner: u32, quad: Quad) -> Vertex {
    let right = (corner & 1u) == 1u;
    let bottom = (corner & 2u) == 2u;
    var out: Vertex;
    out.position = vec4<f32>(
        select(quad.corners.x, quad.corners.z, right),
        select(quad.corners.y, quad.corners.w, bottom),
        0.0,
        1.0,
    );
    out.uv = vec2<f32>(select(quad.uv.x, quad.uv.z, right), select(quad.uv.y, quad.uv.w, bottom));
    out.color = quad.color;
    out.own_colors = quad.kind.x;
    return out;
}

// Out with each color already multiplied by its alpha, as the blend
// expects. The atlas holds a glyph as white with its coverage as
// alpha, and a rect samples a white pixel: both take the quad's color.
// A color glyph keeps its own, already multiplied, and takes only the
// quad's alpha.
@fragment
fn fs_main(vertex: Vertex) -> @location(0) vec4<f32> {
    let texel = textureSample(atlas, atlas_sampler, vertex.uv);
    if (vertex.own_colors > 0.5) {
        return texel * vertex.color.a;
    }
    let alpha = vertex.color.a * texel.a;
    return vec4<f32>(vertex.color.rgb * alpha, alpha);
}
