struct PostParams {
    values: vec4<f32>,
}

@group(0) @binding(0) var scene_color: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: PostParams;

struct FullscreenPoint {
    @builtin(position) position: vec4<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> FullscreenPoint {
    let corners = array(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return FullscreenPoint(vec4(corners[index], 0.0, 1.0));
}

fn aces_fitted(color: vec3<f32>) -> vec3<f32> {
    let x = max(color, vec3(0.0));
    return clamp(
        (x * (2.51 * x + vec3(0.03))) / (x * (2.43 * x + vec3(0.59)) + vec3(0.14)),
        vec3(0.0),
        vec3(1.0),
    );
}

fn linear_to_srgb(color: vec3<f32>) -> vec3<f32> {
    let low = color * 12.92;
    let high = 1.055 * pow(max(color, vec3(0.0)), vec3(1.0 / 2.4)) - vec3(0.055);
    return select(low, high, color > vec3(0.0031308));
}

@fragment
fn fragment(point: FullscreenPoint) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(point.position.xy);
    let hdr = textureLoad(scene_color, pixel, 0).rgb * params.values.x;
    let mapped = aces_fitted(hdr);
    let output = select(mapped, linear_to_srgb(mapped), params.values.y > 0.5);
    return vec4(output, 1.0);
}
