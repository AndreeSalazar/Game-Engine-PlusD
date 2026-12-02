#version 450
layout(location = 0) in vec3 surface_normal;
layout(location = 1) in float altitude;
layout(location = 0) out vec4 target;

void main() {
    vec3 normal = normalize(surface_normal);
    vec3 sun = normalize(vec3(-0.70, 0.55, -0.40));
    float light = 0.35 + 0.65 * max(dot(normal, sun), 0.0);
    float rock = smoothstep(0.14, 0.65, 1.0 - normal.y + smoothstep(52.0, 90.0, altitude) * 0.28);
    vec3 albedo = mix(vec3(0.13, 0.28, 0.08), vec3(0.42, 0.35, 0.24), rock);
    target = vec4(albedo * light, 1.0);
}
