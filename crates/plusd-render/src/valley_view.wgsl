struct Camera {
    eye_and_aspect: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
    sky_and_brightness: vec4<f32>,
    projection: vec4<f32>,
}

@group(0) @binding(0) var<uniform> camera: Camera;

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

fn with_fog(color: vec3<f32>, world: vec3<f32>) -> vec4<f32> {
    let distance = length(world - camera.eye_and_aspect.xyz);
    let outer = max(abs(world.x), abs(world.z));
    let fog = max(0.86 * smoothstep(115.0, 435.0, distance), smoothstep(216.0, 256.0, outer));
    return vec4(mix(color * camera.sky_and_brightness.w, camera.sky_and_brightness.xyz, fog), 1.0);
}
