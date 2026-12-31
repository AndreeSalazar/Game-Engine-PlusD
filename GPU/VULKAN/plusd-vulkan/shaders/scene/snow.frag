#version 450
layout(binding=0) uniform sampler2D geometry;
layout(location=0) in vec2 uv;
layout(location=1) flat in float viewDepth;
layout(location=2) flat in vec2 style;
layout(location=3) flat in vec4 burstTint;
layout(location=4) flat in float nightGain;
layout(location=0) out vec4 target;
layout(push_constant) uniform SnowView {
    vec4 eyeAspect;
    vec4 rightFocal;
    vec4 upStorm;
    vec4 forwardTime;
    vec4 shelterMin;
    vec4 shelterMax;
    vec4 cover;
    vec4 glassPane;
} snow;

// Match the finite vertical slab in glass-pane.frag. Bake extends the
// plane beyond its rectangle so a refracted tap just outside the outline
// can still find the background smoke. The normal pass only removes smoke
// where the pane actually draws, including the same opaque depth guards.
float paneBackFraction(float opaqueDepth, bool bake){
    if(snow.cover.w>=-2.5) return 0.;
    vec2 size=vec2(textureSize(geometry,0));
    vec2 xy=2.*gl_FragCoord.xy/size-1.;
    vec3 ray=normalize(snow.forwardTime.xyz+(xy.x*snow.eyeAspect.w*snow.rightFocal.xyz
                        -xy.y*snow.upStorm.xyz)/snow.rightFocal.w);
    float yaw=snow.shelterMin.w;
    vec3 normal=vec3(sin(yaw),0.,-cos(yaw));
    float den=dot(ray,normal);
    if(abs(den)<.02) return 0.;
    float hit=dot(snow.shelterMax.xyz-snow.eyeAspect.xyz,normal)/den;
    if(hit<=.025) return 0.;
    vec3 front=snow.eyeAspect.xyz+ray*hit;
    vec3 local=front-snow.shelterMax.xyz;
    vec3 tangent=vec3(cos(yaw),0.,sin(yaw));
    if(!bake && (abs(dot(local,tangent))>snow.glassPane.x || abs(local.y)>snow.glassPane.y)) return 0.;
    float frontDepth=dot(front-snow.eyeAspect.xyz,snow.forwardTime.xyz);
    if(opaqueDepth>0. && opaqueDepth<=frontDepth+.003) return 0.;
    if(den>0.) normal=-normal;
    vec3 inside=refract(ray,normal,1./snow.glassPane.z);
    float denIn=-dot(inside,normal);
    if(denIn<.02) return 0.;
    vec3 exitPoint=front+inside*(snow.shelterMax.w/denIn);
    float exitDepth=dot(exitPoint-snow.eyeAspect.xyz,snow.forwardTime.xyz);
    if(opaqueDepth>0. && opaqueDepth<=exitDepth+.003) return 0.;
    return smoothstep(frontDepth,max(frontDepth+.001,exitDepth),viewDepth);
}

// Split transmittance, not opacity: (1-a_front)*(1-a_back)=1-a.
float splitSmoke(float alpha, float fraction){
    if(fraction<=0.) return 0.;
    if(fraction>=1.) return alpha;
    return 1.-pow(max(1.-alpha,0.),fraction);
}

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
        if(snow.cover.w < -2.5){
            bool bake=snow.cover.w < -3.5;
            float back=paneBackFraction(opaqueDepth,bake);
            alpha=splitSmoke(clamp(alpha,0.,1.),bake?back:1.-back);
            if(alpha<=0.) discard;
        }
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
