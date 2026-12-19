// One instance per rectangle, its corners already in clip space.
struct Quad {
    @location(0) corners: vec4<f32>, // left, top, right, bottom
    @location(1) color: vec4<f32>,
};

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

// Four vertices make a triangle strip: (left, top), (right, top),
// (left, bottom), (right, bottom).
@vertex
fn vs_main(@builtin(vertex_index) corner: u32, quad: Quad) -> Vertex {
    let x = select(quad.corners.x, quad.corners.z, (corner & 1u) == 1u);
    let y = select(quad.corners.y, quad.corners.w, (corner & 2u) == 2u);
    var out: Vertex;
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.color = quad.color;
    return out;
}

@fragment
fn fs_main(vertex: Vertex) -> @location(0) vec4<f32> {
    return vertex.color;
}
