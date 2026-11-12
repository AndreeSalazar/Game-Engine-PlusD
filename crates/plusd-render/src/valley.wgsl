struct Camera {
    eye_and_aspect: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
    sky_and_brightness: vec4<f32>,
    projection: vec4<f32>,
}

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var base_color: texture_2d<f32>;
@group(1) @binding(1) var base_sampler: sampler;

struct SurfacePoint {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tint: vec4<f32>,
}

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) model_x: vec4<f32>,
    @location(3) model_y: vec4<f32>,
    @location(4) model_z: vec4<f32>,
    @location(5) translation: vec4<f32>,
    @location(6) tint: vec4<f32>,
}

fn project(input: VertexInput) -> SurfacePoint {
    let basis = mat3x3(input.model_x.xyz, input.model_y.xyz, input.model_z.xyz);
    let world = basis * input.position + input.translation.xyz;
    let offset = world - camera.eye_and_aspect.xyz;
    let depth = dot(offset, camera.forward.xyz);
    let focal = camera.projection.x;
    let near = camera.projection.y;
    let far = camera.projection.z;
    let clip = vec4(
        dot(offset, camera.right.xyz) * focal / camera.eye_and_aspect.w,
        dot(offset, camera.up.xyz) * focal,
        (depth - near) * far / (far - near),
        depth,
    );
    return SurfacePoint(clip, world, basis * input.normal, input.tint);
}

@vertex
fn vertex(input: VertexInput) -> SurfacePoint {
    return project(input);
}

struct ModelPoint {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tint: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) cutoff: f32,
}

@vertex
fn model_vertex(input: VertexInput, @location(7) uv: vec2<f32>) -> ModelPoint {
    let point = project(input);
    return ModelPoint(point.clip, point.world, point.normal, point.tint, uv, input.model_x.w);
}

fn field_sample(cell: vec2<i32>) -> f32 {
    let coordinates = bitcast<vec2<u32>>(cell);
    var hash = coordinates.x * 1664525u ^ coordinates.y * 1013904223u;
    hash = (hash ^ (hash >> 16u)) * 2246822519u;
    return f32(hash >> 8u) / 16777215.0;
}

fn field_noise(position: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(position));
    let fraction = fract(position);
    let weight = fraction * fraction * (3.0 - 2.0 * fraction);
    let near = mix(field_sample(cell), field_sample(cell + vec2(1, 0)), weight.x);
    let far = mix(field_sample(cell + vec2(0, 1)), field_sample(cell + vec2(1, 1)), weight.x);
    return mix(near, far, weight.y);
}

fn lighting(normal: vec3<f32>) -> f32 {
    let sun = normalize(vec3(-0.70, 0.55, -0.40));
    let light = dot(normal, sun);
    return 0.56 + 0.22 * smoothstep(0.22, 0.28, light)
        + 0.22 * smoothstep(0.49, 0.55, light);
}

fn with_fog(color: vec3<f32>, world: vec3<f32>) -> vec4<f32> {
    let distance = length(world - camera.eye_and_aspect.xyz);
    let outer = max(abs(world.x), abs(world.z));
    let fog = max(0.86 * smoothstep(115.0, 435.0, distance), smoothstep(216.0, 256.0, outer));
    return vec4(mix(color * camera.sky_and_brightness.w, camera.sky_and_brightness.xyz, fog), 1.0);
}

@fragment
fn fragment(point: SurfacePoint) -> @location(0) vec4<f32> {
    let normal = normalize(point.normal);
    let band = lighting(normal);
    let field = 0.75 * field_noise(point.world.xz * 0.052)
        + 0.25 * field_noise(point.world.xz * 0.18);
    let green = mix(vec3(0.08, 0.23, 0.056), vec3(0.37, 0.54, 0.12), field);
    let dry = vec3(0.55, 0.34, 0.11);
    let earth = smoothstep(0.08, 0.29, 1.0 - normal.y) * 0.76
        + smoothstep(64.0, 105.0, point.world.y) * 0.23;
    let lit = mix(green, dry, earth) * band + vec3(0.012, 0.021, 0.027);
    let color = mix(lit, point.tint.rgb * (0.64 + 0.36 * band), point.tint.a);

    return with_fog(color, point.world);
}

@fragment
fn model_fragment(point: ModelPoint, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let texel = textureSample(base_color, base_sampler, point.uv);
    if texel.a * point.tint.a < point.cutoff {
        discard;
    }
    let band = lighting(normalize(select(-point.normal, point.normal, front)));
    return with_fog(texel.rgb * point.tint.rgb * (0.64 + 0.36 * band), point.world);
}
