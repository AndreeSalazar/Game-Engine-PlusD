@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var nearest: sampler;

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tint: vec4<f32>,
}

@vertex
fn vertex(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) offset: vec2<f32>, @location(3) tint: vec4<f32>) -> Vertex {
    return Vertex(vec4(position.xy + offset, position.z, 1.0), uv, tint);
}

@fragment
fn fragment(input: Vertex) -> @location(0) vec4<f32> {
    return textureSample(image, nearest, input.uv) * input.tint;
}
