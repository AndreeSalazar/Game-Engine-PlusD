#version 450
#include "materials/winter-wind.glsl"

// Instances are deterministic particles inside an advected world-space lattice.
// The eye only selects a bounded block of cells; it never offsets the flakes.
layout(push_constant) uniform SnowView {
    vec4 eyeAspect;
    vec4 rightFocal;
    vec4 upStorm;
    vec4 forwardTime;
    vec4 shelterMin; // .w: bit-cast project seed
    vec4 shelterMax; // .w: signed load scale; positive when the shelter is present
} snow;
layout(location=0) out vec2 uv;
layout(location=1) flat out float viewDepth;
layout(location=2) flat out vec2 style;
layout(location=3) flat out vec4 burstTint;

const vec2 corners[6]=vec2[](vec2(-1,-1),vec2(1,-1),vec2(1,1),
    vec2(-1,-1),vec2(1,1),vec2(-1,1));
const int side=9;
const float cellM=5.0;
uint hashSnow(uint x) {
    x=(x^(x>>16u))*0x7feb352du;
    x=(x^(x>>15u))*0x846ca68bu;
    return x^(x>>16u);
}
float randSnow(uint x){return float(hashSnow(x)>>8u)/16777216.0;}

void fractureBurst() {
    uint seed=uint(gl_InstanceIndex)*0x9e3779b9u;
    float t=snow.forwardTime.w;
    float fibres=snow.shelterMax.w;
    float life=mix(0.57,1.6,randSnow(seed+36u))*mix(1.0,0.69,fibres);
    if(t>=life) return;
    vec2 drift=vec2(randSnow(seed+3u)-0.5,randSnow(seed+7u)-0.5);
    vec3 velocity=vec3(drift.x,0.20+0.63*randSnow(seed+11u),drift.y)
        *mix(1.8,3.3,fibres)*(-snow.upStorm.w);
    vec3 p=snow.shelterMin.xyz+vec3(drift.x,randSnow(seed+13u)-0.4,drift.y)*0.46
        +velocity*t+vec3(0.30*t*t,-fibres*2.3*t*t,0.16*t*t);
    vec3 delta=p-snow.eyeAspect.xyz;
    float depth=dot(delta,snow.forwardTime.xyz);
    if(depth<0.32) return;
    vec2 pos=vec2(dot(delta,snow.rightFocal.xyz),-dot(delta,snow.upStorm.xyz));
    uv=corners[gl_VertexIndex];
    float scale=mix(0.034,0.179,pow(randSnow(seed+51u),0.57))*(1.0+0.6*t);
    vec2 shape=mix(vec2(1.45,1),vec2(0.59,1.22),fibres);
    gl_Position=vec4((pos+uv*shape*scale)*snow.rightFocal.w/vec2(snow.eyeAspect.w,1),depth*0.5,depth);
    viewDepth=depth;
    float fade=smoothstep(0.0,0.09,t)*(1.0-smoothstep(0.0,life,t));
    style=vec2(fade*(-snow.upStorm.w)*mix(0.62,0.86,fibres),randSnow(seed+89u));
    burstTint=vec4(snow.shelterMax.xyz,1.0+fibres);
}

void main(){
    gl_Position=vec4(2,2,0,1);
    uv=vec2(0);
    viewDepth=1.0;
    style=vec2(0);
    burstTint=vec4(0);
    if(snow.upStorm.w<0.0){fractureBurst();return;}
    int perCell=16*max(1,int(abs(snow.shelterMax.w)));
    int id=gl_InstanceIndex/perCell;
    int slot=gl_InstanceIndex%perCell;
    ivec3 offset=ivec3(id%side,(id/side)%side,id/(side*side))-ivec3(side/2);
    float t=snow.forwardTime.w;
    vec2 drift=winterWindAxis()*winterWindTravel(t);
    vec3 shift=vec3(drift.x,-1.17*t,drift.y);
    ivec3 cell=ivec3(floor((snow.eyeAspect.xyz-shift)/cellM))+offset;
    uint seed=floatBitsToUint(snow.shelterMin.w) ^ uint(cell.x)*0x8da6b343u
        ^ uint(cell.y)*0xd8163841u ^ uint(cell.z)*0xcb1ab31fu ^ uint(slot)*0x9e3779b9u;

    float chance=randSnow(seed^0x9911a3u);
    float opacity=1.0-smoothstep(snow.upStorm.w*0.84,snow.upStorm.w*0.84+0.13,chance);
    if(opacity<0.003) return;

    vec3 p=(vec3(cell)+vec3(randSnow(seed+4u),randSnow(seed+7u),randSnow(seed+10u)))*cellM+shift;
    float phase=randSnow(seed+19u)*6.2831853;
    p+=vec3(0.29*sin(phase+t*2.1),0.13*cos(phase+t*1.35),0.28*sin(phase+t*1.63));

    if(snow.shelterMax.w>0.5){
        vec3 signedBox=max(snow.shelterMin.xyz-p,p-snow.shelterMax.xyz);
        float boundary=max(signedBox.x,max(signedBox.y,signedBox.z));
        opacity*=smoothstep(-0.28,0.32,boundary);
        vec2 boxCenter=0.5*(snow.shelterMin.xz+snow.shelterMax.xz);
        vec2 fromHouse=p.xz-boxCenter;
        vec2 wind=winterWindAxis();
        float down=dot(fromHouse,wind);
        float across=abs(dot(fromHouse,vec2(-wind.y,wind.x)));
        float wake=smoothstep(1.0,5.0,down)*(1.0-smoothstep(6.4,11.0,down))
                   *(1.0-smoothstep(2.1,4.3,across))
                   *(1.0-smoothstep(snow.shelterMax.y-0.4,snow.shelterMax.y+1.1,p.y));
        opacity*=1.0-0.74*wake;
    }

    vec3 delta=p-snow.eyeAspect.xyz;
    float radius=length(delta);
    opacity*=smoothstep(0.33,1.05,radius)*(1.0-smoothstep(15.5,19.8,radius));
    float depth=dot(delta,snow.forwardTime.xyz);
    if(depth<0.24 || opacity<0.006) return;

    vec2 vs=vec2(dot(delta,snow.rightFocal.xyz),-dot(delta,snow.upStorm.xyz));
    if(abs(vs.x)*snow.rightFocal.w>(depth+0.12)*snow.eyeAspect.w ||
       abs(vs.y)*snow.rightFocal.w>depth+0.12) return;
    float scale=mix(0.0075,0.027,pow(randSnow(seed+3u),2.1));
    vec2 windSpeed=winterWindAxis()*winterWindSpeed(t);
    vec3 velocity=vec3(windSpeed.x,-1.17,windSpeed.y);
    // Align the streak with projected world velocity, including perspective.
    float zSpeed=dot(velocity,snow.forwardTime.xyz);
    vec2 speed=vec2(dot(velocity,snow.rightFocal.xyz),-dot(velocity,snow.upStorm.xyz));
    vec2 projected=speed-vs*zSpeed/depth;
    vec2 along=normalize(projected+vec2(0.0001,0.0001));
    vec2 normal=vec2(along.y,-along.x);
    uv=corners[gl_VertexIndex];
    vec2 corner=scale*(normal*uv.x+along*uv.y*mix(1.13,2.12,randSnow(seed+25u)));
    vec2 clip=(vs+corner)*snow.rightFocal.w/vec2(snow.eyeAspect.w,1);
    gl_Position=vec4(clip,0.5*depth,depth);
    viewDepth=depth;
    style=vec2(opacity,randSnow(seed+53u));
}
