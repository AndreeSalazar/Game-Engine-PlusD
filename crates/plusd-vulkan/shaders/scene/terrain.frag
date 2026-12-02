#version 450
layout(location = 0) in vec3 surface_normal;
layout(location = 1) in float altitude;
layout(location=2) flat in float surface_type;
layout(location=3) in vec2 local_xz;
layout(location = 0) out vec4 target;

void main() {
    vec3 normal = normalize(surface_normal);
    vec3 sun = normalize(vec3(-0.70, 0.55, -0.40));
    float light = 0.35 + 0.65 * max(dot(normal, sun), 0.0);
    float rock = smoothstep(0.14, 0.65, 1.0 - normal.y + smoothstep(52.0, 90.0, altitude) * 0.28);
    vec3 albedo = mix(vec3(0.13, 0.28, 0.08), vec3(0.42, 0.35, 0.24), rock);
    if (surface_type == 1.0) {
        float ripple = sin(dot(local_xz, vec2(0.62,0.28))) * cos(dot(local_xz, vec2(-0.21,0.39)));
        albedo = mix(vec3(0.026,0.18,0.20), vec3(0.09,0.32,0.33), 0.5 + 0.5*ripple);
    }
    target = vec4(albedo * light, 1.0);
}
