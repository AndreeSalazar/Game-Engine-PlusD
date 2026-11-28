struct LocalPointLight {
    position_radius: vec4<f32>,
    color_intensity: vec4<f32>,
}

struct ContactFootprint {
    position_height: vec4<f32>,
    radii_strength: vec4<f32>,
}

struct LocalLightBlocker {
    min: vec4<f32>,
    max: vec4<f32>,
}

struct LocalLighting {
    counts: vec4<f32>,
    lights: array<LocalPointLight, 8>,
    contacts: array<ContactFootprint, 32>,
    blockers: array<LocalLightBlocker, 24>,
}

@group(0) @binding(1) var<uniform> local_lighting: LocalLighting;

struct LightSample {
    direction: vec3<f32>,
    radiance: vec3<f32>,
}

fn segment_hits_box(world: vec3<f32>, direction: vec3<f32>, distance: f32, blocker: LocalLightBlocker) -> bool {
    // Exclude the receiver and emitter endpoints to avoid self intersections.
    var entry = 0.012;
    var exit = distance - 0.012;
    if exit <= entry {
        return false;
    }
    for (var axis = 0u; axis < 3u; axis++) {
        let component = direction[axis];
        let origin = world[axis];
        let lower = blocker.min[axis];
        let upper = blocker.max[axis];
        if abs(component) < 1e-6 {
            if origin < lower || origin > upper {
                return false;
            }
            continue;
        }
        let a = (lower - origin) / component;
        let b = (upper - origin) / component;
        entry = max(entry, min(a, b));
        exit = min(exit, max(a, b));
        if entry >= exit {
            return false;
        }
    }
    return true;
}

fn point_light(index: u32, world: vec3<f32>, normal: vec3<f32>) -> LightSample {
    let light = local_lighting.lights[index];
    let delta = light.position_radius.xyz - world;
    let radius = light.position_radius.w;
    let distance_squared = dot(delta, delta);
    // A light outside the receiver's hemisphere contributes zero direct light.
    if distance_squared >= radius * radius || dot(delta, normal) <= 0.0 {
        return LightSample(vec3(0.0), vec3(0.0));
    }
    let distance = sqrt(distance_squared);
    let direction = delta / max(distance, 0.001);
    for (var i = 0u; i < u32(local_lighting.counts.z); i++) {
        if segment_hits_box(world, direction, distance, local_lighting.blockers[i]) {
            return LightSample(direction, vec3(0.0));
        }
    }
    let normalized_distance = distance_squared / (radius * radius);
    let edge = 1.0 - normalized_distance * normalized_distance;
    let falloff = edge * edge / max(distance_squared, 0.25);
    let daylight = smoothstep(0.28, 1.0, camera.sky_and_brightness.w);
    let radiant = light.color_intensity.rgb * light.color_intensity.w * falloff
        * mix(1.0, 0.55, daylight);
    return LightSample(direction, radiant);
}

fn local_diffuse(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var result = vec3(0.0);
    for (var i = 0u; i < u32(local_lighting.counts.x); i++) {
        let sample = point_light(i, world, n);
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
