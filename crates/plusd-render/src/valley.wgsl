@group(1) @binding(0) var base_color: texture_2d<f32>;
@group(1) @binding(1) var base_sampler: sampler;

struct SkyPoint {
    @builtin(position) clip: vec4<f32>,
    @location(0) ray: vec3<f32>,
}

@vertex
fn sky_vertex(@builtin(vertex_index) index: u32) -> SkyPoint {
    let corners = array(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    let xy = corners[index];
    let ray = camera.forward.xyz
        + (camera.right.xyz * xy.x * camera.eye_and_aspect.w + camera.up.xyz * xy.y) / camera.projection.x;
    return SkyPoint(vec4(xy, 1.0, 1.0), ray);
}

@fragment
fn sky_fragment(point: SkyPoint) -> @location(0) vec4<f32> {
    return vec4(sky_color(normalize(point.ray).y), 1.0);
}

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
    return SurfacePoint(world_to_clip(world), world, basis * input.normal, input.tint);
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
    @location(5) @interpolate(flat) fade: f32,
}

@vertex
fn model_vertex(input: VertexInput, @location(7) uv: vec2<f32>) -> ModelPoint {
    var point = project(input);
    if input.model_z.w > 0.0 && input.model_x.w >= 0.0 {
        let phase = camera.projection.w * 6.2831853;
        let breeze = sin(phase * 3.0 + dot(input.translation.xz, vec2(0.41, 0.28)));
        point.world += vec3(0.21, 0.0, 0.12) * breeze * input.model_z.w * input.position.y;
        point.clip = world_to_clip(point.world);
    }
    return ModelPoint(point.clip, point.world, point.normal, point.tint, uv, input.model_x.w, input.model_y.w);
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
    let pattern = field_sample(vec2<i32>(point.clip.xy));
    if texel.a * point.tint.a < point.cutoff
        || (point.fade > 0.0 && pattern < point.fade)
        || (point.fade < 0.0 && point.fade > -1.0 && pattern >= -point.fade) {
        discard;
    }
    let band = lighting(normalize(select(-point.normal, point.normal, front)));
    return with_fog(texel.rgb * point.tint.rgb * (0.64 + 0.36 * band), point.world);
}
