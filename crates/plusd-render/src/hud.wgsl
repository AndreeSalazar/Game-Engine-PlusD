struct Point {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) bounds: vec4<f32>,
    @location(1) color: vec4<f32>
) -> Point {
    let corners = array(
        vec2(0.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 0.0),
        vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 1.0)
    );
    let xy = bounds.xy + corners[index] * vec2(bounds.z, -bounds.w);
    return Point(vec4(xy, 0.0, 1.0), color);
}

@fragment
fn fragment(point: Point) -> @location(0) vec4<f32> {
    return point.color;
}
