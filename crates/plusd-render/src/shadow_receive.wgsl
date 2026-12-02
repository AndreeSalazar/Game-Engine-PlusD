struct ShadowMap {
    projections: array<mat4x4<f32>, 3>,
    params: vec4<f32>,
    splits: vec4<f32>,
}

@group(2) @binding(0) var<uniform> shadow: ShadowMap;
@group(2) @binding(1) var shadow_depth: texture_depth_2d_array;
@group(2) @binding(2) var shadow_sampler: sampler_comparison;

// Recover the receiver plane in one cascade's clip coordinates. The rows of the
// orthographic projection are orthogonal, so each inverse axis is row / |row|².
fn receiver_depth_slope(projection: mat4x4<f32>, normal: vec3<f32>) -> vec2<f32> {
    let basis = transpose(projection);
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

fn shadow_sample(
    projection: mat4x4<f32>,
    layer: i32,
    uv: vec2<f32>,
    offset: vec2<f32>,
    depth: f32,
    slope: vec2<f32>,
    texel: f32,
) -> f32 {
    let sample_uv = clamp(uv + offset, vec2(texel * 0.5), vec2(1.0 - texel * 0.5));
    return textureSampleCompareLevel(
        shadow_depth,
        shadow_sampler,
        sample_uv,
        layer,
        depth + dot(sample_uv - uv, slope),
    );
}

// Picks the closest cascade that still covers this receiver.
fn cascade_index(world: vec3<f32>) -> i32 {
    let depth = dot(world - camera.eye_and_aspect.xyz, camera.forward.xyz);
    if depth <= shadow.splits.x {
        return 0;
    }
    if depth <= shadow.splits.y {
        return 1;
    }
    return 2;
}

fn sunlight_visibility(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if shadow.params.z == 0.0 {
        return 1.0;
    }
    let layer = cascade_index(world);
    let projection = shadow.projections[layer];
    let clip = (projection * vec4(world, 1.0)).xyz;
    let edge = max(abs(clip.x), abs(clip.y));
    if edge >= 1.0 || clip.z <= 0.0 || clip.z >= 1.0 {
        return 1.0;
    }
    let uv = clip.xy * vec2(0.5, -0.5) + vec2(0.5);
    let sun = normalize(camera.sun_direction.xyz);
    let bias = mix(0.00014, 0.000045, clamp(dot(sun, normal), 0.0, 1.0));
    let texel = shadow.params.y;
    let winter = camera.terrain_options.x > 0.5;
    let fine = camera.terrain_options.w > 0.5;
    let adaptive = camera.terrain_options.w == 1.0;
    let center = select((floor(uv / texel) + vec2(0.5)) * texel, uv, winter || fine);
    let spacing = texel * select(1.0, 2.15, winter) * select(1.0, 0.6, fine);
    let radius = select(1, 2, fine);
    let weight_radius = f32(radius) + 0.5;
    let depth_slope = receiver_depth_slope(projection, normal);
    var lit = 0.0;
    var total_weight = 0.0;
    var min_sample = 1.0;
    var max_sample = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = (center - uv) + vec2(f32(x), f32(y)) * spacing;
            let distance = abs(offset) / spacing;
            let weight = max(weight_radius - distance.x, 0.0) * max(weight_radius - distance.y, 0.0);
            let sample = shadow_sample(projection, layer, uv, offset, clip.z - bias, depth_slope, texel);
            min_sample = min(min_sample, sample);
            max_sample = max(max_sample, sample);
            lit += weight * sample;
            total_weight += weight;
        }
    }
    // The central footprint scouts for a transition. Reference keeps the full outer ring.
    if fine && (!adaptive || min_sample < 0.999 && max_sample > 0.001) {
        for (var i = -2; i <= 2; i++) {
            for (var side = 0u; side < 4u; side++) {
                if side > 1u && abs(i) == 2 {
                    continue;
                }
                let edge_coord = select(-2.0, 2.0, side % 2u == 1u);
                let grid = select(vec2(f32(i), edge_coord), vec2(edge_coord, f32(i)), side > 1u);
                let weight = (2.5 - abs(grid.x)) * (2.5 - abs(grid.y));
                lit += weight * shadow_sample(
                    projection,
                    layer,
                    uv,
                    grid * spacing,
                    clip.z - bias,
                    depth_slope,
                    texel,
                );
                total_weight += weight;
            }
        }
    }
    let influence = (1.0 - smoothstep(0.78, 1.0, edge)) * shadow.params.z;
    return 1.0 - 0.56 * influence * (1.0 - lit / max(total_weight, 0.001));
}
