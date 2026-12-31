#version 450
// One transparent parallel slab, current opaque frame only.
// Bounded screen-space estimate; no offscreen ray tracing or multiple panes.
layout(binding=0) uniform sampler2D sceneHDR;
layout(binding=1) uniform sampler2D geometry;
layout(binding=7) uniform sampler2D sceneMotion;
layout(binding=8) uniform sampler2D sceneLight;
layout(binding=9) uniform sampler2D planarColor;
layout(binding=11) uniform sampler2D deltaHDR;
layout(binding=12) uniform sampler2D smokeBehind;
layout(push_constant) uniform Pane {
    vec4 eye; vec4 right; vec4 up; vec4 forward; // up.w: planar bit 0, back smoke bit 1
    vec3 center; float halfWidth; float halfHeight; float ior; float thickness;
    float absorbR; float absorbG; float absorbB; float yaw;
    uint lightDir; uint keyCloud; uint skyAmbient; float strength; float exposure;
} pane;
layout(location=0) out vec4 target;
#include "../post/curva-filmica.glsl"
#include "../water/reflejo-pantalla.glsl"

vec3 currentColor(ivec2 p){
    vec4 scene=texelFetch(sceneHDR,p,0);
    vec3 v=scene.rgb;
    if(pane.forward.w>.5) v+=texelFetch(deltaHDR,p,0).rgb;
    // A refracted water tap must retain the current planar radiance. Reuse
    // its wave footprint and Fresnel/transmission weight; do not resample
    // a stale producer or replace the entire water material with reflection.
    float depth=texelFetch(geometry,p,0).w;
    uint producers=uint(pane.up.w);
    if((producers&1u)!=0u && scene.a==1.0 && depth>0.0){
        vec4 motion=texelFetch(sceneMotion,p,0);
        float footprint=clamp(motion.z,0.0,1.0);
        vec2 uv=(vec2(p)+.5)/vec2(textureSize(sceneHDR,0))
               +motion.xy*min(.12,.03+depth*.004);
        vec2 border=min(uv,1.0-uv);
        float weight=smoothstep(0.0,.06,min(border.x,border.y))*mix(1.0,.85,footprint);
        vec4 water=texelFetch(sceneLight,p,0);
        vec3 reflected=waterPlanarRadiance(uv,footprint);
        v+=(reflected-water.rgb)*(weight*water.a);
    }
    // The current-frame back layer is premultiplied and already depth
    // tested against opaque geometry. Refract it along with the water tap
    // before applying slab absorption, Fresnel and exposure.
    if((producers&2u)!=0u){
        vec4 smoke=texelFetch(smokeBehind,p,0);
        v=smoke.rgb+v*(1.-clamp(smoke.a,0.,1.));
    }
    return max(v,vec3(0.));
}
void main(){
    ivec2 size=textureSize(sceneHDR,0), pixel=ivec2(gl_FragCoord.xy);
    vec2 xy=2.*gl_FragCoord.xy/vec2(size)-1.;
    vec3 ray=normalize(pane.forward.xyz+(xy.x*pane.eye.w*pane.right.xyz-xy.y*pane.up.xyz)/pane.right.w);
    vec3 normal=vec3(sin(pane.yaw),0.,-cos(pane.yaw));
    vec3 tangent=vec3(cos(pane.yaw),0.,sin(pane.yaw));
    float den=dot(ray,normal);
    if(abs(den)<.02) discard;
    float hit=dot(pane.center-pane.eye.xyz,normal)/den;
    if(hit<=.025) discard;
    vec3 front=pane.eye.xyz+ray*hit, local=front-pane.center;
    if(abs(dot(local,tangent))>pane.halfWidth || abs(local.y)>pane.halfHeight) discard;
    float frontDepth=dot(front-pane.eye.xyz,pane.forward.xyz);
    float background=texelFetch(geometry,pixel,0).w;
    if(background>0. && background<=frontDepth+.003) discard;
    if(den>0.) normal=-normal;
    // Snell entry/exit for a parallel slab. Emergent ray is parallel to input,
    // but its origin is displaced by the path through the dielectric.
    vec3 inside=refract(ray,normal,1./pane.ior);
    float denIn=-dot(inside,normal);
    if(denIn<.02) discard;
    float travel=pane.thickness/denIn;
    vec3 exitPoint=front+inside*travel;
    vec3 exitRay=refract(inside,normal,pane.ior);
    float depthExit=dot(exitPoint-pane.eye.xyz,pane.forward.xyz);
    if(background>0. && background<=depthExit+.003) discard;
    ivec2 sampled=pixel;
    if(background>depthExit+.003 && dot(exitRay,pane.forward.xyz)>.02){
        vec3 q=exitPoint+exitRay*((background-depthExit)/dot(exitRay,pane.forward.xyz))-pane.eye.xyz;
        vec2 uv=vec2(dot(q,pane.right.xyz)/pane.eye.w,-dot(q,pane.up.xyz))*pane.right.w/background;
        vec2 screen=(uv*.5+.5)*vec2(size);
        if(all(greaterThanEqual(screen,vec2(0.)))&&all(lessThan(screen,vec2(size)))){
            ivec2 tap=ivec2(screen);
            float depth=texelFetch(geometry,tap,0).w;
            if(depth>depthExit+.003) sampled=tap;
        }
    }
    vec3 absorbed=currentColor(sampled)*exp(-vec3(pane.absorbR,pane.absorbG,pane.absorbB)*travel);
    float f0=pow((pane.ior-1.)/(pane.ior+1.),2.);
    float fresnel=f0+(1.-f0)*pow(1.-clamp(-dot(ray,normal),0.,1.),5.);
    vec3 sky=unpackUnorm4x8(pane.skyAmbient).rgb;
    vec3 color=mix(absorbed,sky,fresnel)*exp2(pane.exposure);
    if(((pane.lightDir>>24)&3u)==2u) color=filmicAces(color);
    target=vec4(max(color,vec3(0.)),1.);
}
