struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Vertex {
    let positions = array(vec2(0.0, 0.68), vec2(-0.64, -0.58), vec2(0.64, -0.58));
    let colors = array(vec3(1.0, 0.2, 0.15), vec3(0.15, 1.0, 0.2), vec3(0.2, 0.3, 1.0));
    return Vertex(vec4(positions[index], 0.0, 1.0), colors[index]);
}

@fragment
fn fragment(input: Vertex) -> @location(0) vec4<f32> {
    return vec4(input.color, 1.0);
}