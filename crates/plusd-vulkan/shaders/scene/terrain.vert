#version 450
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location=2) in float material;
layout(location=2) flat out float surface_type;
layout(location=3) out vec2 local_xz;
layout(location=4) out vec3 ray;
layout(location = 0) out vec3 surface_normal;
layout(location = 1) out float altitude;
layout(push_constant) uniform Camera {
    vec4 eye_aspect;
    vec4 right_focal;
    vec4 up_near;
    vec4 forward_far;
} camera;

layout(location=3) in vec3 base_color;
layout(location=5) out vec3 tint;
void main() {
    tint = base_color;
    vec3 delta = position - camera.eye_aspect.xyz;
    float depth = dot(delta, camera.forward_far.xyz);
    float near_plane = camera.up_near.w;
    float far_plane = camera.forward_far.w;
    gl_Position = vec4(
        dot(delta, camera.right_focal.xyz) * camera.right_focal.w / camera.eye_aspect.w,
        -dot(delta, camera.up_near.xyz) * camera.right_focal.w,
        (depth - near_plane) * far_plane / (far_plane - near_plane),
        depth
    );
    surface_normal = normal;
    altitude = position.y;
    surface_type = material;
    local_xz = position.xz;
    ray = delta;
    if (material == 2.0) {
        gl_Position = vec4(position.xy, 0.99999994, 1.0);
        ray = camera.forward_far.xyz + (position.x * camera.eye_aspect.w * camera.right_focal.xyz
            - position.y * camera.up_near.xyz) / camera.right_focal.w;
    }
}
