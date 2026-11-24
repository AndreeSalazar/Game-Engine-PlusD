struct Camera {
    eye_and_aspect: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
    sky_and_brightness: vec4<f32>,
    projection: vec4<f32>,
    reflection_clip: vec4<f32>,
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
        dot(offset, camera.right.xyz) * focal / camera.eye_and_aspect.w,
        dot(offset, camera.up.xyz) * focal,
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
    let fog = max(0.86 * smoothstep(55.0, 345.0, distance), smoothstep(216.0, 256.0, outer));
    return vec4(mix(color * camera.sky_and_brightness.w + local, sky_color(ray.y / max(distance, 0.1)), fog), 1.0);
}
