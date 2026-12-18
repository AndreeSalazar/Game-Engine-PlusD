struct Camera {
    eye_and_aspect: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
    sky_and_brightness: vec4<f32>,
    projection: vec4<f32>,
    reflection_clip: vec4<f32>,
    fog_color_and_falloff: vec4<f32>,
    fog_range_opacity_height: vec4<f32>,
    terrain_options: vec4<f32>,
    snow_trail: array<vec4<f32>, 8>,
    atlas_origin: vec4<f32>,
    // Direction toward the sun. Shared by shadows, sky and water shading.
    sun_direction: vec4<f32>,
}

@group(0) @binding(0) var<uniform> camera: Camera;

fn below_reflection_plane(world_y: f32) -> bool {
    return camera.reflection_clip.y > 0.0 && world_y < camera.reflection_clip.x;
}

fn world_to_clip(world: vec3<f32>) -> vec4<f32> {
    let offset = world - camera.eye_and_aspect.xyz;
    let depth = dot(offset, camera.forward.xyz);
    let focal = camera.projection.x;
    let near = camera.projection.y;
    let far = camera.projection.z;
    return vec4(
        dot(offset, camera.right.xyz) * focal / camera.eye_and_aspect.w + camera.reflection_clip.z * depth,
        dot(offset, camera.up.xyz) * focal + camera.reflection_clip.w * depth,
        (depth - near) * far / (far - near),
        depth,
    );
}

fn sky_color(elevation: f32) -> vec3<f32> {
    let base = camera.sky_and_brightness.xyz;
    let daylight = smoothstep(0.28, 1.0, camera.sky_and_brightness.w);
    let horizon = base * vec3(1.0, 0.99, 0.91) + daylight * vec3(0.08, 0.057, 0.020);
    let zenith = base * vec3(0.45, 0.70, 0.96);
    return mix(horizon, zenith, smoothstep(0.0, 0.62, elevation));
}

fn with_fog(color: vec3<f32>, world: vec3<f32>) -> vec4<f32> {
    return with_local_fog(color, vec3(0.0), world);
}

fn with_local_fog(color: vec3<f32>, local: vec3<f32>, world: vec3<f32>) -> vec4<f32> {
    let ray = world - camera.eye_and_aspect.xyz;
    let distance = length(ray);
    let outer = max(abs(world.x), abs(world.z));
    let atlas_distance = max(abs(ray.x), abs(ray.z));
    let edge = select(smoothstep(216.0, 256.0, outer),
        smoothstep(148.0, 190.0, atlas_distance), camera.atlas_origin.z > 0.0);
    let sky = sky_color(ray.y / max(distance, 0.1));
    let lit = color * camera.sky_and_brightness.w + local;
    let profile = camera.fog_range_opacity_height;
    // A zero end distance identifies scenes that use the legacy valley profile.
    if profile.y == 0.0 {
        let fog = max(0.86 * smoothstep(55.0, 345.0, distance), edge);
        return vec4(mix(lit, sky, fog), 1.0);
    }
    let height_weight = exp(-max(0.0, world.y - profile.w) * camera.fog_color_and_falloff.w);
    let fog = profile.z * smoothstep(profile.x, profile.y, distance) * height_weight;
    let tint = camera.fog_color_and_falloff.rgb * camera.sky_and_brightness.w;
    // The finite valley edge still converges to the actual background.
    return vec4(mix(mix(lit, tint, fog), sky, edge), 1.0);
}
