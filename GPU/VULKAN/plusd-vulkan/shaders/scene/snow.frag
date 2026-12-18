#version 450
layout(binding=0) uniform sampler2D geometry;
layout(location=0) in vec2 uv;
layout(location=1) flat in float viewDepth;
layout(location=2) flat in vec2 style;
layout(location=3) flat in vec4 burstTint;
layout(location=0) out vec4 target;

void main() {
    float opaqueDepth=texelFetch(geometry,ivec2(gl_FragCoord.xy),0).w;
    float visible=opaqueDepth>0.0?smoothstep(0.04,0.36,opaqueDepth-viewDepth):1.0;
    float r2=dot(uv,uv);
    if(burstTint.w>0.0){
        float fibres=burstTint.w-1.0;
        float soft=1.0-smoothstep(mix(0.01,0.29,fibres),0.96,r2);
        float alpha=soft*visible*style.x*mix(0.21,0.63,fibres);
        if(alpha<0.006) discard;
        target=vec4(burstTint.rgb*mix(0.87,1.12,style.y),alpha);
        return;
    }
    float coverage=1.0-smoothstep(0.14,0.91,r2);
    float alpha=coverage*visible*style.x*mix(0.21,0.63,style.y);
    if(alpha<0.007) discard;
    vec3 color=mix(vec3(0.61,0.71,0.82),vec3(0.96,0.97,1.0),style.y);
    target=vec4(color,alpha);
}
