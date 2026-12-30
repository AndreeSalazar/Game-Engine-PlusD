#version 450
layout(binding=0) uniform sampler2D geometry;
layout(location=0) in vec2 uv;
layout(location=1) flat in float viewDepth;
layout(location=2) flat in vec2 style;
layout(location=3) flat in vec4 burstTint;
layout(location=4) flat in float nightGain;
layout(location=0) out vec4 target;

float trailHash(vec2 p){
    vec3 q=fract(vec3(p.xyx)*.1031);
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
float trailNoise(vec2 p){
    vec2 f=fract(p),i=floor(p); f=f*f*(3.-2.*f);
    return mix(mix(trailHash(i),trailHash(i+vec2(1,0)),f.x),
               mix(trailHash(i+vec2(0,1)),trailHash(i+vec2(1,1)),f.x),f.y);
}

void main() {
    float opaqueDepth=texelFetch(geometry,ivec2(gl_FragCoord.xy),0).w;
    float visible=opaqueDepth>0.0?smoothstep(0.04,0.36,opaqueDepth-viewDepth):1.0;
    float r2=dot(uv,uv);
    if(burstTint.w==7.0){
        vec2 q=uv*3.5+style.y*18.;
        float density=mix(trailNoise(q),trailNoise(q*3.1+4.0),.38);
        float falloff=(1.-smoothstep(.02,.99,r2))*smoothstep(.32,.76,density);
        float alpha=falloff*visible*style.x;
        if(alpha<.003) discard;
        target=vec4(burstTint.rgb*mix(.74,1.22,density)*nightGain,alpha);
        return;
    }
    if(burstTint.w>0.0){
        bool grit=burstTint.w>=3.0 && burstTint.w<5.0;
        bool settle=burstTint.w>=5.0;
        float fibres=grit?burstTint.w-3.0:(settle?0.0:burstTint.w-1.0);
        float depthGap=opaqueDepth-viewDepth;
        if(grit){
            // Asymmetric, almost opaque flakes. No colliders or per-flake CPU updates.
            float edge=max(abs(uv.x+0.23*uv.y)*0.76+abs(uv.y)*0.51,
                abs(uv.y-0.14*uv.x)*0.84);
            float alpha=(1.0-smoothstep(0.64,0.92,edge))*style.x
                *(opaqueDepth>0.0?smoothstep(-0.005,0.035,depthGap):1.0);
            if(alpha<0.025) discard;
            float face=mix(0.65,1.18,style.y)*mix(0.71,1.31,step(-0.38,uv.x+0.58*uv.y));
            target=vec4(burstTint.rgb*face*nightGain,alpha);
            return;
        }
        float rim=r2+0.08*sin(uv.x*17.0+style.y*23.0)*cos(uv.y*13.0);
        float soft=1.0-smoothstep(mix(0.04,0.29,fibres),0.96,rim);
        float alpha=soft*visible*style.x*(settle?0.16:mix(0.24,0.63,fibres));
        if(alpha<0.006) discard;
        target=vec4(burstTint.rgb*mix(0.81,1.16,style.y)*nightGain,alpha);
        return;
    }
    float coverage=1.0-smoothstep(0.14,0.91,r2);
    float alpha=coverage*visible*style.x*mix(0.21,0.63,style.y);
    if(alpha<0.007) discard;
    vec3 color=mix(vec3(0.61,0.71,0.82),vec3(0.96,0.97,1.0),style.y);
    target=vec4(color*nightGain,alpha);
}
