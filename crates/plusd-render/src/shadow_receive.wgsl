struct ShadowMap {
    projection: mat4x4<f32>,
    params: vec4<f32>,
}

@group(2) @binding(0) var<uniform> shadow: ShadowMap;
@group(2) @binding(1) var shadow_depth: texture_depth_2d;
@group(2) @binding(2) var shadow_sampler: sampler_comparison;

// Recover the receiver plane in shadow clip coordinates. The rows of the
// orthographic projection are orthogonal, so each inverse axis is row / |row|².
fn receiver_depth_slope(normal: vec3<f32>) -> vec2<f32> {
    let basis = transpose(shadow.projection);
    let x = basis[0].xyz;
    let y = basis[1].xyz;
    let z = basis[2].xyz;
    let nz = dot(normal, z) / max(dot(z, z), 1e-12);
    // Avoid unstable plane extrapolation when the light grazes the receiver.
    let safe_nz = select(-1.0, 1.0, nz >= 0.0) * max(abs(nz), 0.10 * inverseSqrt(max(dot(z, z), 1e-12)));
    let nx = dot(normal, x) / max(dot(x, x), 1e-12);
    let ny = dot(normal, y) / max(dot(y, y), 1e-12);
    return vec2(-2.0 * nx, 2.0 * ny) / safe_nz;
}

fn sunlight_visibility(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if shadow.params.z == 0.0 {
        return 1.0;
    }
    let clip = (shadow.projection * vec4(world, 1.0)).xyz;
    let edge = max(abs(clip.x), abs(clip.y));
    if edge >= 1.0 || clip.z <= 0.0 || clip.z >= 1.0 {
        return 1.0;
    }
    let uv = clip.xy * vec2(0.5, -0.5) + vec2(0.5);
    let sun = normalize(vec3(-0.70, 0.55, -0.40));
    let bias = mix(0.00014, 0.000045, clamp(dot(sun, normal), 0.0, 1.0));
    let texel = shadow.params.y;
    let winter = camera.terrain_options.x > 0.5;
    let fine = camera.terrain_options.w > 0.5;
    let center = select((floor(uv / texel) + vec2(0.5)) * texel, uv, winter || fine);
    let spacing = texel * select(1.0, 2.15, winter) * select(1.0, 0.6, fine);
    let radius = select(1, 2, fine);
    let weight_radius = f32(radius) + 0.5;
    let depth_slope = receiver_depth_slope(normal);
    var lit = 0.0;
    var total_weight = 0.0;
    for (var y = -radius; y <= radius; y++) {
        for (var x = -radius; x <= radius; x++) {
            let tap = center + vec2(f32(x), f32(y)) * spacing;
            let distance = abs(tap - uv) / spacing;
            let weight = max(weight_radius - distance.x, 0.0) * max(weight_radius - distance.y, 0.0);
            let sample_uv = clamp(tap, vec2(texel * 0.5), vec2(1.0 - texel * 0.5));
            let receiver_depth = clip.z + dot(sample_uv - uv, depth_slope) - bias;
            lit += weight * textureSampleCompareLevel(
                shadow_depth, shadow_sampler, sample_uv, receiver_depth
            );
            total_weight += weight;
        }
    }
    let influence = (1.0 - smoothstep(0.78, 1.0, edge)) * shadow.params.z;
    return 1.0 - 0.56 * influence * (1.0 - lit / max(total_weight, 0.001));
}
