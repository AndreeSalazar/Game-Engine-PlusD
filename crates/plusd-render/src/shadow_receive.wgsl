struct ShadowMap {
    projection: mat4x4<f32>,
    params: vec4<f32>,
}

@group(2) @binding(0) var<uniform> shadow: ShadowMap;
@group(2) @binding(1) var shadow_depth: texture_depth_2d;
@group(2) @binding(2) var shadow_sampler: sampler_comparison;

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
    let bias = mix(0.00070, 0.00025, clamp(dot(sun, normal), 0.0, 1.0));
    let texel = shadow.params.y;
    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            lit += textureSampleCompareLevel(
                shadow_depth, shadow_sampler, uv + vec2(f32(x), f32(y)) * texel, clip.z - bias
            );
        }
    }
    let influence = (1.0 - smoothstep(0.78, 1.0, edge)) * shadow.params.z;
    return 1.0 - 0.56 * influence * (1.0 - lit / 9.0);
}
