#version 450
layout(binding=0) uniform sampler2D sceneImage;
layout(binding=1) uniform sampler2D overlayImage;
layout(location=0) in vec2 uv;
layout(location=0) out vec4 target;
void main() {
    vec4 overlay=texture(overlayImage,uv);
    vec3 scene=texture(sceneImage,uv).rgb;
    target=vec4(mix(scene,overlay.rgb,overlay.a),1.0);
}
