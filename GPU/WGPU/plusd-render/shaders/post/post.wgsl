struct PostParams {
    values: array<vec4<f32>, 12>,
}

@group(0) @binding(0) var scene_color: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: PostParams;
@group(0) @binding(2) var scene_depth: texture_depth_2d;
@group(0) @binding(3) var history_color_depth: texture_2d<f32>;

struct FullscreenPoint {
    @builtin(position) position: vec4<f32>,
}

struct ResolveOutput {
    @location(0) display: vec4<f32>,
    @location(1) history: vec4<f32>,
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

fn linear_view_depth(depth: f32, near: f32, far: f32) -> f32 {
    return near * far / max(far - depth * (far - near), 1.0e-6);
}

fn within_depth(sample_depth: f32, expected: f32) -> bool {
    return sample_depth > 0.0 && abs(sample_depth - expected) <= max(0.04, expected * 0.006);
}

fn history_sample(pixel_position: vec2<f32>, expected_depth: f32, size: vec2<i32>) -> vec4<f32> {
    let base = vec2<i32>(floor(pixel_position));
    let fraction = fract(pixel_position);
    let p00 = clamp(base, vec2(0), size - vec2(1));
    let p10 = clamp(base + vec2(1, 0), vec2(0), size - vec2(1));
    let p01 = clamp(base + vec2(0, 1), vec2(0), size - vec2(1));
    let p11 = clamp(base + vec2(1, 1), vec2(0), size - vec2(1));
    let h00 = textureLoad(history_color_depth, p00, 0);
    let h10 = textureLoad(history_color_depth, p10, 0);
    let h01 = textureLoad(history_color_depth, p01, 0);
    let h11 = textureLoad(history_color_depth, p11, 0);
    let w00 = (1.0 - fraction.x) * (1.0 - fraction.y);
    let w10 = fraction.x * (1.0 - fraction.y);
    let w01 = (1.0 - fraction.x) * fraction.y;
    let w11 = fraction.x * fraction.y;
    var color = vec3(0.0);
    var total = 0.0;
    if within_depth(h00.a, expected_depth) {
        color += h00.rgb * w00;
        total += w00;
    }
    if within_depth(h10.a, expected_depth) {
        color += h10.rgb * w10;
        total += w10;
    }
    if within_depth(h01.a, expected_depth) {
        color += h01.rgb * w01;
        total += w01;
    }
    if within_depth(h11.a, expected_depth) {
        color += h11.rgb * w11;
        total += w11;
    }
    if total <= 1.0e-5 {
        return vec4(0.0);
    }
    return vec4(color / total, 1.0);
}

fn temporal_resolve(pixel: vec2<i32>, scene: vec4<f32>, depth: f32, size: vec2<i32>) -> vec4<f32> {
    let current = scene.rgb;
    if params.values[4].w < 0.5 || scene.a < 0.999 || depth >= 0.999999 {
        return vec4(current, -1.0);
    }

    let current_near = params.values[4].y;
    let current_far = params.values[4].z;
    let current_view_depth = linear_view_depth(depth, current_near, current_far);
    let screen_ndc = vec2(
        2.0 * (f32(pixel.x) + 0.5) / f32(size.x) - 1.0,
        1.0 - 2.0 * (f32(pixel.y) + 0.5) / f32(size.y),
    );
    let unjittered_ndc = screen_ndc - params.values[5].xy;
    let current_ray = params.values[3].xyz
        + params.values[1].xyz * (unjittered_ndc.x * params.values[0].w / params.values[4].x)
        + params.values[2].xyz * (unjittered_ndc.y / params.values[4].x);
    let world = params.values[0].xyz + current_ray * current_view_depth;
    if params.values[11].z < 0.5 {
        return vec4(current, current_view_depth);
    }

    let previous_offset = world - params.values[6].xyz;
    let previous_view_depth = dot(previous_offset, params.values[9].xyz);
    if previous_view_depth <= params.values[10].y {
        return vec4(current, current_view_depth);
    }
    let previous_ndc = vec2(
        dot(previous_offset, params.values[7].xyz) * params.values[10].x
            / (params.values[6].w * previous_view_depth),
        dot(previous_offset, params.values[8].xyz) * params.values[10].x / previous_view_depth,
    ) + params.values[5].zw;
    let previous_uv = vec2(previous_ndc.x * 0.5 + 0.5, 0.5 - previous_ndc.y * 0.5);
    if any(previous_uv < vec2(0.0)) || any(previous_uv > vec2(1.0)) {
        return vec4(current, current_view_depth);
    }
    let previous_pixel = previous_uv * vec2<f32>(size) - vec2(0.5);
    let history = history_sample(previous_pixel, previous_view_depth, size);
    if history.a < 0.5 {
        return vec4(current, current_view_depth);
    }

    var low = current;
    var high = current;
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            let neighbor = clamp(pixel + vec2(x, y), vec2(0), size - vec2(1));
            let neighbor_depth = textureLoad(scene_depth, neighbor, 0);
            if neighbor_depth < 0.999999 {
                let neighbor_view_depth = linear_view_depth(neighbor_depth, current_near, current_far);
                if abs(neighbor_view_depth - current_view_depth) <= max(0.05, current_view_depth * 0.01) {
                    let color = textureLoad(scene_color, neighbor, 0).rgb;
                    low = min(low, color);
                    high = max(high, color);
                }
            }
        }
    }
    let margin = max((high - low) * 0.10, vec3(0.002));
    let clamped_history = clamp(history.rgb, low - margin, high + margin);
    return vec4(mix(current, clamped_history, params.values[11].w), current_view_depth);
}

@fragment
fn fragment(point: FullscreenPoint) -> ResolveOutput {
    let pixel = vec2<i32>(point.position.xy);
    let size = textureDimensions(scene_color);
    let scene = textureLoad(scene_color, pixel, 0);
    var depth = 1.0;
    if params.values[4].w > 0.5 {
        depth = textureLoad(scene_depth, pixel, 0);
    }
    let resolved = temporal_resolve(pixel, scene, depth, vec2<i32>(size));
    let mapped = aces_fitted(resolved.rgb * params.values[11].x);
    let output = select(mapped, linear_to_srgb(mapped), params.values[11].y > 0.5);
    return ResolveOutput(vec4(output, 1.0), resolved);
}
