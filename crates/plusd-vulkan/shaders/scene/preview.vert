#version 450

layout(location = 0) out vec3 color;

const vec2 positions[3] = vec2[](
    vec2(-0.52, 0.55), vec2(0.52, 0.55), vec2(0.0, -0.55)
);
const vec3 colors[3] = vec3[](
    vec3(0.12, 0.85, 0.75), vec3(0.18, 0.32, 0.94), vec3(0.93, 0.64, 0.24)
);

void main() {
    gl_Position = vec4(positions[gl_VertexIndex], 0.0, 1.0);
    color = colors[gl_VertexIndex];
}
