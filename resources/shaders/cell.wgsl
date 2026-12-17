// cell.wgsl — Flux terminal cell/glyph renderer
//
// Renders glyphs as instanced quads.
// Each glyph is one instance of a shared unit quad.
// Single draw call for all visible glyphs.

// ── Vertex inputs ──────────────────────────────────────────────

// Per-vertex (from quad vertex buffer, step_mode: Vertex)
struct QuadVertex {
    @location(0) quad_pos: vec2<f32>,   // unit quad position (0-1)
    @location(1) quad_uv: vec2<f32>,    // unit quad UV (0-1)
};

// Per-instance (from instance buffer, step_mode: Instance)
struct CellInstance {
    @location(2) cell_pos: vec2<f32>,      // screen position (pixels)
    @location(3) cell_size: vec2<f32>,     // glyph size (pixels)
    @location(4) glyph_uv: vec4<f32>,      // atlas region: [u, v, w, h]
    @location(5) fg_color: vec4<f32>,
    @location(6) bg_color: vec4<f32>,
    // A drawn shape: x = corner radius, y = border width,
    // z = shadow blur (all pixels). All zero = a plain cell.
    // w = 1 for a glyph with colors of its own (an emoji).
    @location(7) shape: vec4<f32>,
};

// ── Uniforms ───────────────────────────────────────────────────

struct Uniforms {
    projection: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var glyph_atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;

// ── Vertex stage ───────────────────────────────────────────────

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) fg_color: vec4<f32>,
    @location(2) bg_color: vec4<f32>,
    @location(3) local: vec2<f32>,   // pixel position inside the quad
    @location(4) size: vec2<f32>,    // quad size in pixels
    @location(5) shape: vec4<f32>,
};

@vertex
fn vs_main(vertex: QuadVertex, instance: CellInstance) -> VertexOutput {
    // Scale unit quad to glyph size and offset to glyph position
    let world_pos = instance.cell_pos + vertex.quad_pos * instance.cell_size;

    var out: VertexOutput;
    out.clip_position = uniforms.projection * vec4(world_pos, 0.0, 1.0);

    // Map unit UV (0-1) to this glyph's region in the atlas
    out.uv = instance.glyph_uv.xy + vertex.quad_uv * instance.glyph_uv.zw;

    out.fg_color = instance.fg_color;
    out.bg_color = instance.bg_color;
    out.local = vertex.quad_pos * instance.cell_size;
    out.size = instance.cell_size;
    out.shape = instance.shape;

    return out;
}

// ── Fragment stage ─────────────────────────────────────────────

// Signed distance from `p` (measured from the box's center) to the
// edge of a box with half-size `half` and corner radius `r`.
// Negative inside.
fn round_box(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half + vec2(r, r);
    return length(max(q, vec2(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // The atlas holds a glyph as white with its coverage as alpha,
    // and a color glyph (an emoji) as its own colors, each already
    // multiplied by its alpha, and that alpha.
    let texel = textureSample(glyph_atlas, atlas_sampler, in.uv);
    let glyph_alpha = texel.a;

    if (in.shape.w > 0.5) {
        // A color glyph over the background: the glyph's own colors
        // where it is, the background's where it is not. The text
        // color gives only its alpha (how opaque the text is).
        // The colors read from the atlas are multiplied; what
        // goes out is not (the blend multiplies by alpha itself).
        let behind = in.bg_color.a * (1.0 - glyph_alpha);
        let alpha = behind + in.fg_color.a * glyph_alpha;
        let rgb = (in.bg_color.rgb * behind + texel.rgb * in.fg_color.a) / max(alpha, 0.0001);
        return vec4(rgb, alpha);
    }

    let radius = in.shape.x;
    let border = in.shape.y;
    let blur = in.shape.z;
    if (radius <= 0.0 && border <= 0.0 && blur <= 0.0) {
        // Where glyph exists -> foreground color. Where empty -> background color.
        return mix(in.bg_color, in.fg_color, glyph_alpha);
    }

    let half = in.size * 0.5;
    let p = in.local - half;

    if (blur > 0.0) {
        // A soft shadow: the quad is the casting box grown by `blur`
        // on every side, and the color fades out across that margin.
        let box = max(half - vec2(blur, blur), vec2(0.0, 0.0));
        let r = min(radius, min(box.x, box.y));
        let d = round_box(p, box, r);
        let fade = 1.0 - smoothstep(-blur, blur, d);
        return vec4(in.bg_color.rgb, in.bg_color.a * fade * fade);
    }

    // A filled box with round corners: bg is the fill, fg the border.
    let r = min(radius, min(half.x, half.y));
    let d = round_box(p, half, r);
    let cover = clamp(0.5 - d, 0.0, 1.0);
    var color = in.bg_color;
    if (border > 0.0) {
        let inside = clamp(0.5 - (d + border), 0.0, 1.0);
        color = mix(in.fg_color, in.bg_color, inside);
    }
    return vec4(color.rgb, color.a * cover);
}
