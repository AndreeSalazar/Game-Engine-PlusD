struct WaterUniform {
    bounds: vec4<f32>,
    level_and_phase: vec4<f32>,
}

@group(1) @binding(0) var<uniform> water: WaterUniform;
@group(1) @binding(1) var scene_depth: texture_depth_2d;
@group(1) @binding(2) var reflected_scene: texture_2d<f32>;

struct WaterPoint {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

@vertex
fn water_vertex(@builtin(vertex_index) vertex: u32) -> WaterPoint {
    let corners = array(
        vec2(0.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 0.0),
        vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 1.0)
    );
    let p = mix(water.bounds.xy, water.bounds.zw, corners[vertex]);
    let world = vec3(p.x, water.level_and_phase.x, p.y);
    return WaterPoint(world_to_clip(world), world);
}

fn linear_depth(ndc: f32) -> f32 {
    let near = camera.projection.y;
    let far = camera.projection.z;
    return near * far / (far - ndc * (far - near));
}

fn reflection_color(pixel: vec2<f32>, slope: vec2<f32>, sky: vec3<f32>) -> vec3<f32> {
    if water.level_and_phase.z == 0.0 {
        return sky;
    }
    let screen = pixel / vec2<f32>(textureDimensions(scene_depth));
    // The reflected camera flips its right axis to keep triangle winding.
    let uv = vec2(1.0 - screen.x, screen.y) + slope * vec2(-0.075, 0.075);
    let edge = min(min(uv.x, uv.y), 1.0 - max(uv.x, uv.y));
    let dims = textureDimensions(reflected_scene);
    let coord = clamp(uv * vec2<f32>(dims) - vec2(0.5), vec2(0.0), vec2<f32>(dims - vec2(1u)));
    let lo = vec2<i32>(floor(coord));
    let hi = min(lo + vec2(1), vec2<i32>(dims) - vec2(1));
    let t = fract(coord);
    let a = mix(textureLoad(reflected_scene, lo, 0).rgb, textureLoad(reflected_scene, vec2(hi.x, lo.y), 0).rgb, t.x);
    let b = mix(textureLoad(reflected_scene, vec2(lo.x, hi.y), 0).rgb, textureLoad(reflected_scene, hi, 0).rgb, t.x);
    return mix(sky, mix(a, b, t.y), smoothstep(0.0, 0.055, edge));
}

fn lamp_glints(world: vec3<f32>, normal: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    let nv = dot(normal, eye);
    if nv <= 0.0 {
        return vec3(0.0);
    }
    // A small roughness floor broadens point lights to keep the highlights legible.
    let roughness = 0.25;
    let a2 = roughness * roughness * roughness * roughness;
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    var result = vec3(0.0);
    for (var i = 0u; i < u32(local_lighting.counts.x); i++) {
        let lamp = point_light(i, world, normal);
        let nl = dot(normal, lamp.direction);
        if lamp.direction.y <= 0.0 || nl <= 0.0 || all(lamp.radiance == vec3(0.0)) {
            continue;
        }
        let sum = eye + lamp.direction;
        let half_vector = sum * inverseSqrt(max(dot(sum, sum), 1e-6));
        let nh = clamp(dot(normal, half_vector), 0.0, 1.0);
        let vh = clamp(dot(eye, half_vector), 0.0, 1.0);
        let denominator = nh * nh * (a2 - 1.0) + 1.0;
        let distribution = a2 / (3.14159 * denominator * denominator);
        let fresnel = 0.02 + 0.98 * pow(1.0 - vh, 5.0);
        // GGX with Smith-Schlick masking. The incident cosine cancels one
        // term in the BRDF denominator when evaluating reflected radiance.
        let visibility = nl / (4.0 * (nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
        result += lamp.radiance * (distribution * visibility * fresnel);
    }
    return result;
}

@fragment
fn water_fragment(point: WaterPoint) -> @location(0) vec4<f32> {
    let opaque = textureLoad(scene_depth, vec2<i32>(point.clip.xy), 0);
    let path = max(linear_depth(opaque) - linear_depth(point.clip.z), 0.0);
    // Project the gap along this view ray onto world Y to estimate shoreline depth.
    let to_surface = point.world - camera.eye_and_aspect.xyz;
    let down = -to_surface.y / max(dot(to_surface, camera.forward.xyz), 0.1);
    let shore = path * down;
    let phase = water.level_and_phase.y * 6.2831853;
    let surface_xz = point.world.xz - water.bounds.xy;
    let wave = dot(surface_xz, vec2(0.84, 0.48)) + phase * 3.0;
    let ripple = dot(surface_xz, vec2(-1.09, 1.55)) - phase * 5.0;
    let cross_wave = dot(surface_xz, vec2(1.43, -0.92)) - phase * 7.0;
    // Fade normal detail when its wavelength becomes too small on screen.
    let crest = cos(wave) * (1.0 - smoothstep(0.7, 2.0, fwidth(wave)));
    let ripples = cos(ripple) * (1.0 - smoothstep(0.7, 2.0, fwidth(ripple)));
    let cross = cos(cross_wave) * (1.0 - smoothstep(0.7, 2.0, fwidth(cross_wave)));
    let slope = vec2(0.056, 0.032) * crest + vec2(-0.041, 0.058) * ripples
        + vec2(0.043, -0.028) * cross;
    let normal = normalize(vec3(slope.x, 1.0, slope.y));
    let eye = -normalize(to_surface);
    let angle = 1.0 - clamp(dot(normal, eye), 0.0, 1.0);
    let fresnel = 0.02 + 0.98 * angle * angle * angle * angle * angle;
    let depth_tint = 1.0 - exp(-path * 0.72);
    let planar = water.level_and_phase.z > 0.0;
    let shallow = select(vec3(0.11, 0.39, 0.34), vec3(0.15, 0.27, 0.18), planar);
    let deep = select(vec3(0.016, 0.12, 0.17), vec3(0.024, 0.13, 0.105), planar);
    let body = mix(shallow, deep, depth_tint);
    let sky = mix(camera.sky_and_brightness.xyz, vec3(0.12, 0.39, 0.59), 0.48);
    let sun = normalize(camera.sun_direction.xyz);
    let glint = 0.25 * pow(max(dot(normal, normalize(sun + eye)), 0.0), 64.0);
    let bank = 1.0 - smoothstep(0.06, 0.22, shore);
    let foam = bank * smoothstep(0.48, 0.90, 0.5 + 0.18 * crest + 0.20 * ripples + 0.12 * cross);
    let reflection = reflection_color(point.clip.xy, slope, sky);
    let reflectance = select(fresnel * 0.8, 0.14 + fresnel * 0.76, planar);
    let color = mix(body, reflection, reflectance) + glint + 0.23 * foam;
    let opacity = smoothstep(0.0, 0.09, shore)
        * clamp(0.16 + 0.63 * depth_tint + 0.30 * fresnel + 0.4 * foam, 0.0, 0.98);
    let local = lamp_glints(point.world, normal, eye);
    return vec4(with_local_fog(color, local, point.world).rgb, opacity);
}
