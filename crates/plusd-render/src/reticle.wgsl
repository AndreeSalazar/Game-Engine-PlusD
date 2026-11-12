struct OverlayPoint {
    @builtin(position) clip: vec4<f32>,
    @location(0) offset: vec2<f32>,
    @location(1) @interpolate(flat) highlight: u32,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @builtin(instance_index) highlight: u32) -> OverlayPoint {
    let corners = array(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    let corner = corners[index];
    return OverlayPoint(vec4(corner, 0.0, 1.0), corner * 9.0, highlight);
}

@fragment
fn fragment(point: OverlayPoint) -> @location(0) vec4<f32> {
    let p = abs(point.offset);
    let short = min(p.x, p.y);
    let long = max(p.x, p.y);
    if short > 1.55 || long > 6.55 {
        discard;
    }
    if short > 0.75 || long > 5.25 {
        return vec4(0.018, 0.018, 0.018, 1.0);
    }
    let color = select(vec3(0.90), vec3(1.0, 0.66, 0.12), point.highlight == 1u);
    return vec4(color, 1.0);
}
