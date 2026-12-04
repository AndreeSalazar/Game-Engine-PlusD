#version 450
layout(binding=0) uniform sampler2D externalImage;
layout(location=0) in vec2 uv;
layout(location=0) out vec4 target;
void main() {
    target=vec4(texture(externalImage,uv).rgb,1.0);
}
