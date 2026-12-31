// One instance per rect or glyph, its corners already in clip space.
struct Quad {
    @location(0) corners: vec4<f32>, // left, top, right, bottom
    @location(1) uv: vec4<f32>,      // left, top, right, bottom, in the atlas
    @location(2) color: vec4<f32>,
    // x: how the quad's pixels take their color (`Paint` in
    // `quad.rs`). 0 the quad's color, as much as the atlas has there;
    // 1 a glyph with colors of its own; 2 a wavy line; 3 a line in
    // pieces. For a box, in pixels: y its corner radius, z the width
    // of its border. w, in pixels, is how far a shadow spreads: the
    // quad is then no box but its shadow.
    @location(3) kind: vec4<f32>,
    // Width, height, in pixels. Then two measures of a line that is
    // not whole, in pixels. A wavy one: how long one wave is, and how
    // thick its line. One in pieces: how long a piece and its gap are
    // together, and how far into one the quad's left edge is.
    @location(4) size: vec4<f32>,
    @location(5) border_color: vec4<f32>,
    // Left, top, right, bottom, in pixels from the frame's top left:
    // the quad shows only inside it.
    @location(6) clip: vec4<f32>,
};

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) kind: vec4<f32>,
    @location(3) local: vec2<f32>,   // in pixels, from the quad's top left
    @location(4) @interpolate(flat) size: vec2<f32>,
    @location(5) @interpolate(flat) border_color: vec4<f32>,
    @location(6) @interpolate(flat) clip: vec4<f32>,
    @location(7) @interpolate(flat) line: vec2<f32>,
};

// Once round a circle.
const TURN: f32 = 6.283185307;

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
    out.kind = quad.kind;
    out.local = vec2<f32>(select(0.0, quad.size.x, right), select(0.0, quad.size.y, bottom));
    out.size = quad.size.xy;
    out.line = quad.size.zw;
    out.border_color = quad.border_color;
    out.clip = quad.clip;
    return out;
}

// The old Flux's. How far `p`, measured from a box's center, is from
// the edge of a box with half-size `half` and corner radius `r`.
// Negative inside.
fn round_box(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half + vec2<f32>(r, r);
    return length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Out with each color already multiplied by its alpha, as the blend
// expects. The atlas holds a glyph as white with its coverage as
// alpha, and a rect samples a white pixel: both take the quad's color.
// A color glyph keeps its own, already multiplied, and takes only the
// quad's alpha.
@fragment
fn fs_main(vertex: Vertex) -> @location(0) vec4<f32> {
    // Sampled before the clip's test: a texture is sampled only where
    // every pixel of the quad gets there.
    let texel = textureSample(atlas, atlas_sampler, vertex.uv);
    // A pixel's place is its middle, half a pixel in, and a clip's
    // edges are on whole pixels: no pixel is on an edge.
    let at = vertex.position.xy;
    let clip = vertex.clip;
    if (at.x < clip.x || at.y < clip.y || at.x >= clip.z || at.y >= clip.w) {
        discard;
    }
    let paint = vertex.kind.x;
    if (paint > 2.5) {
        // A line in pieces: the first half of each beat is line, half
        // a pixel going to the line, and the rest stays clear. A
        // pixel's place is its middle, so a beat of whole pixels is
        // cut between two of them. `!(a < b)` and not `a >= b`: a
        // beat that is no number draws nothing.
        let beat = vertex.line.x;
        let along = vertex.local.x + vertex.line.y;
        let into = along - beat * floor(along / beat);
        if (!(into < floor(beat * 0.5 + 0.5))) {
            discard;
        }
    } else if (paint > 1.5) {
        // A wavy line: its middle goes up and down by a sine, as far
        // as leaves the line inside the quad at a crest and a trough.
        // How far a pixel is from the line is how far it is above or
        // below the middle, less as the wave is steeper there, and
        // the line's edge fades across one pixel.
        let period = vertex.line.x;
        let thick = vertex.line.y;
        let high = max((vertex.size.y - thick) * 0.5, 0.0);
        let turn = TURN * vertex.local.x / period;
        let middle = vertex.size.y * 0.5 - high * sin(turn);
        let slope = high * TURN / period * cos(turn);
        let away = abs(vertex.local.y - middle) / sqrt(1.0 + slope * slope);
        let cover = clamp((thick + 1.0) * 0.5 - away, 0.0, 1.0);
        let alpha = vertex.color.a * cover;
        return vec4<f32>(vertex.color.rgb * alpha, alpha);
    } else if (paint > 0.5) {
        return texel * vertex.color.a;
    }
    let radius = vertex.kind.y;
    let border = vertex.kind.z;
    let blur = vertex.kind.w;
    if (blur > 0.0) {
        // The old Flux's shadow: the quad is the box that casts it
        // grown by `blur` on every side, and the color fades out
        // across that margin.
        let spread = vertex.size * 0.5;
        let casts = max(spread - vec2<f32>(blur, blur), vec2<f32>(0.0, 0.0));
        let corner = min(radius, min(casts.x, casts.y));
        let from_edge = round_box(vertex.local - spread, casts, corner);
        let fade = 1.0 - smoothstep(-blur, blur, from_edge);
        let shade = vertex.color.a * fade * fade;
        return vec4<f32>(vertex.color.rgb * shade, shade);
    }
    if (radius <= 0.0 && border <= 0.0) {
        let alpha = vertex.color.a * texel.a;
        return vec4<f32>(vertex.color.rgb * alpha, alpha);
    }

    // A box: its edge fades across one pixel, so a corner is smooth.
    let half = vertex.size * 0.5;
    let r = min(radius, min(half.x, half.y));
    let d = round_box(vertex.local - half, half, r);
    let cover = clamp(0.5 - d, 0.0, 1.0);
    var color = vertex.color;
    if (border > 0.0) {
        let inside = clamp(0.5 - (d + border), 0.0, 1.0);
        color = mix(vertex.border_color, vertex.color, inside);
    }
    let alpha = color.a * cover;
    return vec4<f32>(color.rgb * alpha, alpha);
}
