struct LocalPointLight {
    position_radius: vec4<f32>,
    color_intensity: vec4<f32>,
}

struct ContactFootprint {
    position_height: vec4<f32>,
    radii_strength: vec4<f32>,
}

struct LocalLighting {
    counts: vec4<f32>,
    lights: array<LocalPointLight, 8>,
    contacts: array<ContactFootprint, 32>,
}

@group(0) @binding(1) var<uniform> local_lighting: LocalLighting;

struct LightSample {
    direction: vec3<f32>,
    radiance: vec3<f32>,
}

fn point_light(index: u32, world: vec3<f32>) -> LightSample {
    let light = local_lighting.lights[index];
    let delta = light.position_radius.xyz - world;
    let radius = light.position_radius.w;
    let distance_squared = dot(delta, delta);
    if distance_squared >= radius * radius {
        return LightSample(vec3(0.0), vec3(0.0));
    }
    let normalized_distance = distance_squared / (radius * radius);
    let edge = 1.0 - normalized_distance * normalized_distance;
    let falloff = edge * edge / max(distance_squared, 0.25);
    let daylight = smoothstep(0.28, 1.0, camera.sky_and_brightness.w);
    let radiant = light.color_intensity.rgb * light.color_intensity.w * falloff
        * mix(1.0, 0.55, daylight);
    return LightSample(delta * inverseSqrt(max(distance_squared, 1e-6)), radiant);
}

fn local_diffuse(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var result = vec3(0.0);
    for (var i = 0u; i < u32(local_lighting.counts.x); i++) {
        let sample = point_light(i, world);
        result += sample.radiance * (max(dot(sample.direction, n), 0.0) / 3.14159);
    }
    return result;
}

fn contact_visibility(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if normal.y <= 0.25 {
        return 1.0;
    }
    var occlusion = 0.0;
    for (var i = 0u; i < u32(local_lighting.counts.y); i++) {
        let contact = local_lighting.contacts[i];
        let delta = world - contact.position_height.xyz;
        let reach = contact.position_height.w;
        let radius = contact.radii_strength.xy;
        if abs(delta.y) >= reach || any(abs(delta.xz) >= radius) {
            continue;
        }
        let ellipse = delta.xz / radius;
        let footprint = 1.0 - smoothstep(0.04, 1.0, dot(ellipse, ellipse));
        let vertical = 1.0 - smoothstep(0.0, reach, abs(delta.y));
        occlusion = max(occlusion, contact.radii_strength.z * footprint * vertical);
    }
    return 1.0 - occlusion * smoothstep(0.25, 0.9, normal.y);
}
