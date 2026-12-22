#version 450
// Uses the terrain vertex shader so caster and receiver share projection and deformation.
layout(binding=5) uniform sampler2D characterColor;
layout(location=2) flat in float surface_type;
layout(location=12) in vec3 material_uv;
#include "../scene/materials/prop-atlas.glsl"
void main() {
    // Evaluate derivatives before the potentially divergent material branch.
    float scale;
    int wrap;
    vec2 uv=propAtlasUV(material_uv,scale,wrap);
    vec2 dx=dFdx(material_uv.xy)*scale;
    vec2 dy=dFdy(material_uv.xy)*scale;
    if(surface_type==17.0 && propMasked(material_uv)) {
        if(propMaskReject(textureGrad(characterColor,uv,dx,dy),material_uv)) discard;
    }
}
