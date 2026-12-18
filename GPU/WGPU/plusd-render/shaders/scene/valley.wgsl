@group(1) @binding(0) var base_color: texture_2d<f32>;
@group(1) @binding(1) var base_sampler: sampler;
@group(1) @binding(2) var normal_map: texture_2d<f32>;
@group(1) @binding(3) var normal_sampler: sampler;
@group(1) @binding(4) var metallic_roughness: texture_2d<f32>;
@group(1) @binding(5) var metallic_roughness_sampler: sampler;
@group(1) @binding(6) var occlusion: texture_2d<f32>;
@group(1) @binding(7) var occlusion_sampler: sampler;
@group(1) @binding(8) var emission: texture_2d<f32>;
@group(1) @binding(9) var emission_sampler: sampler;

struct Material {
    surface: vec4<f32>,
    emissive_and_pbr: vec4<f32>,
}
@group(1) @binding(10) var<uniform> material: Material;

struct SkyPoint {
    @builtin(position) clip: vec4<f32>,
    @location(0) ray: vec3<f32>,
}

@vertex
fn sky_vertex(@builtin(vertex_index) index: u32) -> SkyPoint {
    let corners = array(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    let jitter = camera.reflection_clip.zw;
    let unjittered = corners[index];
    // Interpolated corner coordinates already subtract the viewport's jitter.
    let sample_position = unjittered;
    let ray = camera.forward.xyz
        + (camera.right.xyz * sample_position.x * camera.eye_and_aspect.w + camera.up.xyz * sample_position.y) / camera.projection.x;
    return SkyPoint(vec4(unjittered + jitter, 1.0, 1.0), ray);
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
    @location(3) @interpolate(flat) reactive: f32,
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
    return SurfacePoint(world_to_clip(world), world, basis * input.normal, input.tint, input.translation.w);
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
    @location(6) @interpolate(flat) reactive: f32,
}

@vertex
fn model_vertex(input: VertexInput, @location(7) uv: vec2<f32>) -> ModelPoint {
    var point = project(input);
    point.world += wind_offset(input.position.y, input.translation.xz, input.model_x.w, input.model_z.w, camera.projection.w);
    point.clip = world_to_clip(point.world);
    let reactive = max(input.translation.w, input.model_z.w);
    return ModelPoint(point.clip, point.world, point.normal, point.tint, uv, input.model_x.w, input.model_y.w, reactive);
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
    let sun = normalize(camera.sun_direction.xyz);
    let light = dot(normal, sun);
    return 0.56 + 0.22 * smoothstep(0.22, 0.28, light)
        + 0.22 * smoothstep(0.49, 0.55, light);
}

fn snow_cover(normal: vec3<f32>, field: f32) -> f32 {
    return smoothstep(0.69, 0.94, normal.y + 0.14 * (field - 0.5));
}

fn snow_albedo(world: vec3<f32>, normal: vec3<f32>, field: f32) -> vec3<f32> {
    let crust = field_noise(world.xz * 0.48);
    let rock = mix(vec3(0.095, 0.13, 0.17), vec3(0.28, 0.31, 0.34), field);
    let snow = mix(vec3(0.52, 0.63, 0.77), vec3(0.87, 0.90, 0.95), 0.7 * field + 0.3 * crust);
    return mix(rock, snow, snow_cover(normal, field));
}

fn snow_trail_distance(position: vec2<f32>) -> f32 {
    var nearest = 256.0;
    for (var i = 0u; i < u32(camera.terrain_options.z); i++) {
        let segment = camera.snow_trail[i];
        let direction = segment.zw - segment.xy;
        let offset = position - segment.xy;
        let along = clamp(dot(offset, direction) / dot(direction, direction), 0.0, 1.0);
        nearest = min(nearest, length(offset - direction * along));
    }
    return nearest;
}

fn textured_snow(point: SurfacePoint, geometric: vec3<f32>, field: f32) -> vec4<f32> {
    let phase = camera.atlas_origin.xy - 12.0 * floor(camera.atlas_origin.xy / 12.0);
    let snow_uv = (point.world.xz + phase) / 3.0;
    let rock_uv = (point.world.xz + phase) / 4.0;
    let snow = textureSample(base_color, base_sampler, snow_uv).rgb;
    let rock = textureSample(occlusion, occlusion_sampler, rock_uv).rgb;
    let snow_normal = textureSample(normal_map, normal_sampler, snow_uv).xyz * 2.0 - 1.0;
    let rock_normal = textureSample(emission, emission_sampler, rock_uv).xyz * 2.0 - 1.0;
    let surface = textureSample(metallic_roughness, metallic_roughness_sampler, snow_uv).rg;
    let cover = snow_cover(geometric, field);
    let distance = length(camera.eye_and_aspect.xyz - point.world);
    let micro = 1.0 - smoothstep(14.0, 76.0, distance);
    let detail = mix(vec3(0.0, 0.0, 1.0), mix(rock_normal, snow_normal, cover), micro);
    let tangent_axis = select(vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, -1.0), abs(geometric.x) > 0.98);
    let tangent = normalize(tangent_axis - geometric * dot(geometric, tangent_axis));
    let normal = normalize(geometric * max(detail.z, 0.3)
        + (tangent * detail.x + cross(tangent, geometric) * detail.y) * 0.76);
    let macro_tint = mix(vec3(0.83, 0.88, 0.93), vec3(1.04), field);
    let ground = mix(mix(vec3(0.19, 0.23, 0.28), rock, micro),
        mix(vec3(0.76, 0.81, 0.87), snow, micro), cover) * macro_tint;
    let distance_to_trail = snow_trail_distance(point.world.xz + camera.atlas_origin.xy);
    let shoulder = 1.0 - smoothstep(1.2, 2.2, distance_to_trail + (field - 0.5) * 0.6);
    let rut = 1.0 - smoothstep(0.14, 0.42, abs(distance_to_trail - 0.79));
    let gravel = clamp(rock * 0.83 + vec3(0.066, 0.073, 0.08), vec3(0.0), vec3(1.0));
    let packed = mix(ground * vec3(0.80, 0.83, 0.87), gravel, micro * (0.32 + 0.46 * rut));
    let albedo = mix(ground, packed, shoulder);
    let roughness = clamp(mix(mix(0.88, surface.g, cover * micro), 0.61, shoulder * rut), 0.12, 1.0);
    let ao = mix(0.9, surface.r, cover);
    let sun = sunlight_visibility(point.world, geometric);
    let contact = contact_visibility(point.world, geometric);
    let lit = shade_pbr(albedo, normal, point.world, roughness, 0.0, ao, sun);
    let local = albedo * local_diffuse(point.world, normal);
    return with_local_fog(lit * contact, local * mix(1.0, contact, 0.45), point.world);
}

@fragment
fn fragment(point: SurfacePoint) -> @location(0) vec4<f32> {
    let normal = normalize(point.normal);
    let band = lighting(normal);
    let surface_xz = point.world.xz + camera.atlas_origin.xy;
    let field = 0.75 * field_noise(surface_xz * 0.052)
        + 0.25 * field_noise(surface_xz * 0.18);
    if camera.terrain_options.y > 0.5 {
        let winter = textured_snow(point, normal, field);
        if point.tint.a == 0.0 {
            var output = winter;
            output.a = select(1.0, 0.0, point.reactive > 0.5);
            return output;
        }
    }
    let green = mix(vec3(0.08, 0.23, 0.056), vec3(0.37, 0.54, 0.12), field);
    let dry = vec3(0.55, 0.34, 0.11);
    let earth = smoothstep(0.08, 0.29, 1.0 - normal.y) * 0.76
        + smoothstep(64.0, 105.0, point.world.y) * 0.23;
    var ground_color = mix(green, dry, earth);
    var ground_light = band;
    if camera.terrain_options.x > 0.5 {
        ground_color = snow_albedo(vec3(surface_xz.x, point.world.y, surface_xz.y), normal, field);
        let sun = normalize(camera.sun_direction.xyz);
        ground_light = 0.53 + 0.47 * max(0.0, dot(normal, sun));
    }
    let lit = ground_color * ground_light + vec3(0.012, 0.021, 0.027);
    let color = mix(lit, point.tint.rgb * (0.64 + 0.36 * band), point.tint.a);

    let contact = contact_visibility(point.world, normal);
    let receiver_color = mix(ground_color, point.tint.rgb, point.tint.a);
    let local = receiver_color * local_diffuse(point.world, normal);
    var output = with_local_fog(color * sunlight_visibility(point.world, normal) * contact,
        local * mix(1.0, contact, 0.45), point.world);
    output.a = select(1.0, 0.0, point.reactive > 0.5);
    return output;
}

@fragment
fn model_fragment(point: ModelPoint, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let du_x = dpdx(point.uv);
    let du_y = dpdy(point.uv);
    let dp_x = dpdx(point.world);
    let dp_y = dpdy(point.world);
    let texel = textureSampleGrad(base_color, base_sampler, point.uv, du_x, du_y);
    let pattern = field_sample(vec2<i32>(point.clip.xy));
    if below_reflection_plane(point.world.y) || texel.a * point.tint.a < point.cutoff
        || (point.fade > 0.0 && pattern < point.fade)
        || (point.fade < 0.0 && point.fade > -1.0 && pattern >= -point.fade) {
        discard;
    }
    var normal = normalize(select(-point.normal, point.normal, front));
    let albedo = texel.rgb * point.tint.rgb;
    // Evaluate receiver bias with the mesh normal, before applying material relief.
    let sun_visibility = sunlight_visibility(point.world, normal);
    let contact = contact_visibility(point.world, normal);
    var lit = albedo * (0.64 + 0.36 * lighting(normal)) * sun_visibility;
    var local = vec3(0.0);
    if material.emissive_and_pbr.w > 0.0 {
        let determinant = du_x.x * du_y.y - du_x.y * du_y.x;
        let sampled = textureSampleGrad(normal_map, normal_sampler, point.uv, du_x, du_y).xyz * 2.0 - 1.0;
        if material.surface.z != 0.0 && abs(determinant) > 1e-10 {
            let t = (dp_x * du_y.y - dp_y * du_x.y) * sign(determinant);
            let b = (dp_y * du_x.x - dp_x * du_y.x) * sign(determinant);
            let orthogonal = t - normal * dot(normal, t);
            if dot(orthogonal, orthogonal) > 1e-12 {
                let tangent = normalize(orthogonal);
                let bitangent = cross(normal, tangent) * select(-1.0, 1.0, dot(cross(normal, tangent), b) >= 0.0);
                let perturbed = (tangent * sampled.x + bitangent * sampled.y) * material.surface.z + normal * sampled.z;
                if dot(perturbed, perturbed) > 1e-8 {
                    normal = normalize(perturbed);
                }
            }
        }
        let packed = textureSampleGrad(metallic_roughness, metallic_roughness_sampler, point.uv, du_x, du_y);
        let roughness = clamp(material.surface.y * packed.g, 0.075, 1.0);
        let metal = material.surface.x * packed.b;
        let ao = mix(1.0, textureSampleGrad(occlusion, occlusion_sampler, point.uv, du_x, du_y).r, material.surface.w);
        lit = shade_pbr(albedo, normal, point.world, roughness, metal, ao, sun_visibility);
        let eye = camera.eye_and_aspect.xyz - point.world;
        let view = eye / max(length(eye), 1e-4);
        for (var i = 0u; i < u32(local_lighting.counts.x); i++) {
            let sample = point_light(i, point.world, normal);
            if any(sample.radiance > vec3(0.0)) {
                local += pbr_direct(albedo, normal, view, sample.direction, roughness, metal) * sample.radiance;
            }
        }
    } else {
        local = albedo * local_diffuse(point.world, normal);
    }
    let glow = textureSampleGrad(emission, emission_sampler, point.uv, du_x, du_y).rgb * material.emissive_and_pbr.rgb;
    var output = with_local_fog(lit * contact, local * mix(1.0, contact, 0.45) + glow, point.world);
    output.a = select(1.0, 0.0, point.reactive > 0.5);
    return output;
}

fn shade_pbr(base: vec3<f32>, n: vec3<f32>, world: vec3<f32>, rough: f32, metal: f32, ao: f32,
    sun_visibility: f32) -> vec3<f32> {
    let l = normalize(camera.sun_direction.xyz);
    let eye = camera.eye_and_aspect.xyz - world;
    let v = eye / max(length(eye), 1e-4);
    let f0 = mix(vec3(0.04), base, metal);
    let ambient = pbr_environment(base, f0, n, v, max(dot(n, v), 0.0), rough, metal, ao);
    let winter = camera.terrain_options.x > 0.5;
    let sky_fill = select(vec3(1.0), vec3(1.04, 1.10, 1.19), winter);
    let direct = select(2.0, 1.68, winter);
    return ambient * sky_fill + pbr_direct(base, n, v, l, rough, metal) * (direct * sun_visibility);
}

fn pbr_direct(base: vec3<f32>, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, metal: f32) -> vec3<f32> {
    let h = (v + l) / max(length(v + l), 1e-4);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 0.0);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let a2 = rough * rough * rough * rough;
    let denom = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / (3.14159 * denom * denom);
    let k = (rough + 1.0) * (rough + 1.0) * 0.125;
    let geometry = (nl / (nl * (1.0 - k) + k)) * (nv / (nv * (1.0 - k) + k));
    let f0 = mix(vec3(0.04), base, metal);
    let fresnel = f0 + (vec3(1.0) - f0) * pow(1.0 - vh, 5.0);
    let specular = distribution * geometry * fresnel / max(4.0 * nl * nv, 1e-4);
    let diffuse = (vec3(1.0) - fresnel) * (1.0 - metal) * base / 3.14159;
    return (diffuse + specular) * nl;
}

fn environment_radiance(elevation: f32) -> vec3<f32> {
    let ground = camera.sky_and_brightness.rgb * vec3(0.20, 0.17, 0.13);
    return mix(ground, sky_color(elevation), smoothstep(-0.16, 0.06, elevation));
}

// Analytic diffuse and specular sky lighting. Rough surfaces converge to an
// average of the hemisphere instead of retaining a sharp reflected horizon.
fn pbr_environment(
    base: vec3<f32>, f0: vec3<f32>, n: vec3<f32>, v: vec3<f32>,
    nv: f32, rough: f32, metal: f32, ao: f32,
) -> vec3<f32> {
    let ground = environment_radiance(-1.0);
    let sky = mix(environment_radiance(0.12), environment_radiance(1.0), 0.55);
    let average = mix(ground, sky, 0.5);
    let irradiance = mix(ground, sky, 0.5 + 0.5 * n.y);
    let reflection = reflect(-v, n);
    let reflected = mix(environment_radiance(reflection.y), average, rough * rough);
    let grazing = max(vec3(1.0 - rough), f0);
    let fresnel = f0 + (grazing - f0) * pow(1.0 - nv, 5.0);
    let diffuse = irradiance * base * (1.0 - metal) * (vec3(1.0) - fresnel) * 0.52;
    let specular = reflected * fresnel * mix(0.78, 0.42, rough);
    return (diffuse + specular) * ao;
}
