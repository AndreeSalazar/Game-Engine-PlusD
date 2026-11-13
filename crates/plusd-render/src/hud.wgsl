@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var atlas_sampler: sampler;

struct Point {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
}

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) bounds: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec4<f32>,
) -> Point {
    let corners = array(
        vec2(0.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 0.0),
        vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 1.0)
    );
    let xy = bounds.xy + corners[index] * vec2(bounds.z, -bounds.w);
    return Point(vec4(xy, 0.0, 1.0), color, mix(uv.xy, uv.zw, corners[index]));
}

@fragment
fn fragment(point: Point) -> @location(0) vec4<f32> {
    return textureSample(atlas, atlas_sampler, point.uv) * point.color;
}
