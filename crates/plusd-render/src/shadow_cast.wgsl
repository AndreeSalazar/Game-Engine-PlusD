struct Sun {
    projection: mat4x4<f32>,
    params: vec4<f32>,
}

@group(0) @binding(0) var<uniform> sun: Sun;
@group(1) @binding(0) var albedo: texture_2d<f32>;
@group(1) @binding(1) var albedo_sampler: sampler;

struct Caster {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) alpha_and_cutoff: vec2<f32>,
}

@vertex
fn caster_vertex(
    @location(0) position: vec3<f32>,
    @location(2) x: vec4<f32>,
    @location(3) y: vec4<f32>,
    @location(4) z: vec4<f32>,
    @location(5) translation: vec4<f32>,
    @location(6) tint: vec4<f32>,
    @location(7) uv: vec2<f32>,
) -> Caster {
    let world = mat3x3(x.xyz, y.xyz, z.xyz) * position + translation.xyz
        + wind_offset(position.y, translation.xz, x.w, z.w, sun.params.x);
    return Caster(sun.projection * vec4(world, 1.0), uv, vec2(tint.a, x.w));
}

@fragment
fn caster_fragment(point: Caster) {
    let alpha = textureSample(albedo, albedo_sampler, point.uv).a * point.alpha_and_cutoff.x;
    if alpha < point.alpha_and_cutoff.y {
        discard;
    }
}
