#version 450
#include "materials/winter-wind.glsl"
#include "scene-probe-data.glsl"
#include "materials/deep-snow.glsl"

// Instances are deterministic particles inside an advected world-space lattice.
// The eye only selects a bounded block of cells; it never offsets the flakes.
layout(push_constant) uniform SnowView {
    vec4 eyeAspect;
    vec4 rightFocal;
    vec4 upStorm;
    vec4 forwardTime;
    vec4 shelterMin; // .w: bit-cast project seed
    vec4 shelterMax; // .w: signed load scale; positive when the shelter is present
    vec4 cover; // packed, feather, thickness, contact kind (0 old, 1 rubble, 2 boot)
    vec4 glassPane; // smoke-only: halfWidth, halfHeight, ior, reserved
} snow;
layout(location=0) out vec2 uv;
layout(location=1) flat out float viewDepth;
layout(location=2) flat out vec2 style;
layout(location=3) flat out vec4 burstTint;
layout(location=4) flat out float nightGain;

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
    int id=gl_InstanceIndex;
    uint eventSeed=uint(int(snow.shelterMin.x*111.0))^uint(int(snow.shelterMin.z*457.0));
    uint seed=uint(id+1)*0x9e3779b9u^eventSeed;
    bool world=snow.cover.w<0.0;
    int flavor=world?int(snow.cover.z+0.5):0;
    float worldScale=world?clamp(snow.cover.x,0.25,32.0):1.0;
    bool boot=snow.cover.w>1.5;
    bool grit=!boot && (world?(flavor==0?id<64:(flavor==1?id<112:false)):id<64);
    bool settle=!boot && id>=176 && (!world||flavor==0);
    float hardness=boot?snow.shelterMax.w:0.0;
    float fibres=boot?0.0:snow.shelterMax.w;
    float power=-snow.upStorm.w;
    float delay=boot?0.039*randSnow(seed+1u):grit?0.041*randSnow(seed+1u)
        :(settle?0.24+0.34*randSnow(seed+1u):0.112*randSnow(seed+1u));
    float t=snow.forwardTime.w-delay;
    float life=boot?mix(0.19,0.42,randSnow(seed+36u)):grit?mix(0.48,1.34,randSnow(seed+36u))
        :(settle?mix(0.52,1.6,randSnow(seed+36u)):mix(0.55,1.65,randSnow(seed+36u)));
    if(t<0.0 || t>=life) return;
    float angle=randSnow(seed+3u)*6.2831853;
    vec2 axis=vec2(cos(angle),sin(angle));
    vec3 origin=snow.shelterMin.xyz;
    float ground=snow.shelterMin.w;
    if(snow.cover.y>0.0) {
        float height=max(0.0,deepSnowSurface(vec3(origin.x,ground,origin.z),snow.cover.xyz).x);
        ground+=height;
        origin.y=ground+(boot?0.033:0.065);
    }
    float scale;
    vec2 shape;
    float spin=randSnow(seed+29u)*6.2831853;
    vec3 p;
    if(world && flavor!=0){
        // Deliberately separate motion profiles: droplets fall, wind curls,
        // pressure expands in a soft radial front. Scale is authored in metres.
        float jitter=randSnow(seed+17u);
        if(flavor==1){
            float reach=worldScale*(0.18+jitter*0.8+t*(0.4+jitter*1.8))*power;
            p=origin+vec3(axis.x*reach,worldScale*(t*(0.6+jitter)-0.62*t*t),axis.y*reach);
            p.y=max(ground+0.03,p.y);
            scale=worldScale*mix(0.035,0.13,randSnow(seed+51u));
            shape=grit?vec2(0.6,1.5):vec2(1.24,0.8);
        }else if(flavor==2){
            float spiral=angle+t*(1.1+jitter);float radius=worldScale*(0.15+t*(0.6+jitter))*power;
            p=origin+vec3(cos(spiral)*radius,worldScale*(t*0.46+(jitter-.5)*.38),sin(spiral)*radius);
            scale=worldScale*mix(0.05,0.18,randSnow(seed+51u))*(1.+t);
            shape=vec2(1.6,0.58);spin=spiral;
        }else{
            float radius=worldScale*(0.3+t*1.65)*power;
            p=origin+vec3(axis.x*radius,worldScale*((jitter-.5)*0.45+t*.1),axis.y*radius);
            scale=worldScale*mix(0.065,0.25,randSnow(seed+51u))*(1.+t);
            shape=vec2(1.5,0.75);spin=angle;
        }
    }else if(boot) {
        float loose=mix(1.0,0.42,hardness);
        vec2 shift=axis*(0.025+t*mix(0.18,0.74,randSnow(seed+11u))*loose);
        p=vec3(origin.x+shift.x,origin.y+t*mix(0.16,0.56,randSnow(seed+13u))*loose,origin.z+shift.y);
        scale=mix(0.015,0.051,randSnow(seed+51u))*(1.0+t*0.75)*loose;
        shape=vec2(1.24,0.80);
    }else if(grit){
        float h=max(origin.y-ground,0.05);
        float speed=mix(1.4,5.5,randSnow(seed+11u))*sqrt(power);
        float up=mix(0.50,2.9,randSnow(seed+13u))*power;
        float land=(up+sqrt(up*up+19.62*h))/9.81;
        float air=min(land,t);
        float bounce=max(0.0,t-land);
        float rebound=(land*9.81-up)*0.27;
        float y=t<land?origin.y+up*t-4.905*t*t:ground+max(0.0,rebound*bounce-4.905*bounce*bounce);
        vec2 shift=axis*(speed*(air+0.21*(1.0-exp(-5.0*bounce))));
        p=vec3(origin.x+shift.x,y+0.012,origin.z+shift.y);
        scale=mix(0.007,0.044,pow(randSnow(seed+51u),2.0))*mix(0.8,1.25,power);
        shape=mix(vec2(0.66,1.0),vec2(0.39,1.45),fibres);
        spin+=(2.0+10.0*randSnow(seed+10u))*(air+bounce*0.18);
    }else if(settle){
        vec2 shift=axis*(0.30+randSnow(seed+17u)*1.20+0.53*t)*power;
        p=vec3(origin.x+shift.x,ground+0.04+t*0.10,origin.z+shift.y);
        scale=mix(0.060,0.16,randSnow(seed+51u))*(1.0+t*0.95);
        shape=vec2(1.52,0.53);
        spin=0.0;
    }else{
        vec2 shift=axis*(0.06+randSnow(seed+17u)*0.42+t*mix(0.28,1.73,randSnow(seed+11u))*power);
        vec2 wind=winterWindAxis()*t*t*.31;
        p=vec3(origin.x+shift.x+wind.x,
            max(ground+0.06,origin.y+(randSnow(seed+13u)-0.48)*0.65+t*(0.08+0.38*randSnow(seed+38u))-fibres*0.55*t*t),
            origin.z+shift.y+wind.y);
        scale=mix(0.028,0.146,pow(randSnow(seed+51u),0.77))*(1.0+0.75*t);
        shape=mix(vec2(1.42,0.83),vec2(0.52,1.20),fibres);
    }
    if(world && flavor==0){
        p=origin+(p-origin)*worldScale;
        p.y=max(ground+0.02,p.y);
        scale*=worldScale;
    }
    vec3 delta=p-snow.eyeAspect.xyz;
    float depth=dot(delta,snow.forwardTime.xyz);
    if(depth<0.28 || depth>(world?1000.0:42.0)) return;
    float detail=world?1.0-smoothstep(650.0,1000.0,depth):1.0-smoothstep(grit?12.0:22.0,42.0,depth);
    vec2 pos=vec2(dot(delta,snow.rightFocal.xyz),-dot(delta,snow.upStorm.xyz));
    uv=corners[gl_VertexIndex];
    vec2 local=uv*shape*scale;
    float cs=cos(spin),sn=sin(spin);
    vec2 corner=mat2(cs,sn,-sn,cs)*local;
    gl_Position=vec4((pos+corner)*snow.rightFocal.w/vec2(snow.eyeAspect.w,1),depth*0.5,depth);
    viewDepth=depth;
    float fade=(grit?1.0:smoothstep(0.0,0.07,t))*(1.0-smoothstep(life*0.36,life,t));
    style=vec2(fade*detail*mix(0.5,1.0,power),randSnow(seed+89u));
    burstTint=vec4(snow.shelterMax.xyz,grit?3.0+fibres:(settle?5.0:1.0+fibres));
}

// A conservative proxy visibility test, not a full volumetric shadow.
bool trailLightVisible(vec3 origin,vec3 p){
    vec3 d=p-origin;
    vec3 inverse=mix(vec3(-1),vec3(1),greaterThanEqual(d,vec3(0)))/max(abs(d),vec3(.00001));
    for(int i=0;i<min(int(probeData.header.y),16);++i){
        ProbeBlocker b=probeData.blockers[i];
        vec3 a=(b.lower.xyz-origin)*inverse,c=(b.upper.xyz-origin)*inverse;
        vec3 lo=min(a,c),hi=max(a,c);
        if(min(min(min(hi.x,hi.y),hi.z),.998)>max(max(max(lo.x,lo.y),lo.z),.002)) return false;
    }
    return true;
}

vec3 trailLighting(vec3 p){
    // Smoke has a fixed fallback tint; no public per-trail tint. The
    // old shelterMax slot now carries pane geometry only in smoke packets.
    if(snow.cover.z<.5) return vec3(.19,.20,.23);
    vec3 rgb=vec3(.055,.08,.12);
    for(int i=0;i<min(int(probeData.header.z),3);++i){
        ScenePointLight l=probeData.pointLights[i];
        vec3 d=l.positionRadius.xyz-p;
        float d2=dot(d,d),r2=l.positionRadius.w*l.positionRadius.w;
        float radial=max(0.,1.-d2/max(r2,.001));
        if(radial<=0. || !trailLightVisible(l.positionRadius.xyz,p)) continue;
        rgb+=l.colorLumens.rgb*min(.55,l.colorLumens.w*.006)*radial*radial/(1.+.6*d2);
    }
    for(int i=0;i<min(int(probeData.header.x),3);++i){
        IrradianceProbe q=probeData.probes[i];
        vec3 d=q.positionRadius.xyz-p;
        float radial=max(0.,1.-dot(d,d)/max(q.positionRadius.w*q.positionRadius.w,.001));
        if(radial<=0. || !trailLightVisible(q.positionRadius.xyz,p)) continue;
        rgb+=q.color.rgb*radial*radial*max(q.directionStrength.w,0.)*.65;
    }
    return max(rgb,vec3(0.))/(1.+max(rgb.r,max(rgb.g,rgb.b)));
}

void smokeTrail(){
    // One moving source; instance index samples its temporal history.
    float age=float(gl_InstanceIndex)/47.;
    float t=snow.forwardTime.w-age*3.2;
    float a=t*1.57079632679;
    float radius=snow.cover.x;
    vec3 p=snow.shelterMin.xyz+radius*vec3(.40*cos(a)+.48*age*sin(a*2.+age*5.),
                          .10*sin(2.*a)+1.48*age,.35*sin(a)+.33*age*cos(a+3.*age));
    float scale=radius*(.10+.68*pow(age,.72));
    vec3 delta=p-snow.eyeAspect.xyz;
    float depth=dot(delta,snow.forwardTime.xyz);
    if(depth<.28 || depth>180.) return;
    vec2 pos=vec2(dot(delta,snow.rightFocal.xyz),-dot(delta,snow.upStorm.xyz));
    uv=corners[gl_VertexIndex];
    float spin=a*.7+age*7.;
    vec2 c=mat2(cos(spin),sin(spin),-sin(spin),cos(spin))*(uv*scale*vec2(1.,.82));
    gl_Position=vec4((pos+c)*snow.rightFocal.w/vec2(snow.eyeAspect.w,1.),depth*.5,depth);
    viewDepth=depth;
    style=vec2(snow.cover.y*(.035+.29*sin(3.14159265*age))*(1.-smoothstep(.62,1.,age)),
               randSnow(uint(gl_InstanceIndex)+41u));
    // Flat per primitive: no per-fragment light queries. Six vertex invocations per quad.
    burstTint=vec4(trailLighting(p),7.);
}

void main(){
    gl_Position=vec4(2,2,0,1);
    uv=vec2(0);
    viewDepth=1.0;
    style=vec2(0);
    burstTint=vec4(0);
    nightGain=1.0-0.68*probeData.winterNight.x;
    if(snow.cover.w < -1.5){smokeTrail();return;}
    if(snow.upStorm.w<0.0){fractureBurst();return;}
    int perCell=max(2,int(abs(snow.shelterMax.w)));
    int id=gl_InstanceIndex/perCell;
    int slot=gl_InstanceIndex%perCell;
    ivec3 offset=ivec3(id%side,(id/side)%side,id/(side*side))-ivec3(side/2);
    float t=snow.forwardTime.w;
    bool fine=(slot%2)==0;
    float fallRate=fine?0.86:1.53;
    float coupling=fine?1.12:0.82;
    vec2 drift=winterWindAxis()*snow.cover.x*coupling;
    vec3 shift=vec3(drift.x,-fallRate*t,drift.y);
    ivec3 cell=ivec3(floor((snow.eyeAspect.xyz-shift)/cellM))+offset;
    uint seed=floatBitsToUint(snow.shelterMin.w) ^ uint(cell.x)*0x8da6b343u
        ^ uint(cell.y)*0xd8163841u ^ uint(cell.z)*0xcb1ab31fu ^ uint(slot)*0x9e3779b9u;

    float chance=randSnow(seed^0x9911a3u);
    float opacity=1.0-smoothstep(snow.upStorm.w*0.94,snow.upStorm.w*0.94+0.11,chance);
    // The last pair fades in progressively when the CPU opens further slots.
    opacity*=fine?0.83:1.0;
    opacity*=smoothstep(0.0,2.0,snow.cover.z-float(slot));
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
    float reach=mix(19.8,23.4,snow.upStorm.w);
    opacity*=smoothstep(0.33,1.05,radius)*(1.0-smoothstep(reach-4.8,reach,radius));
    float depth=dot(delta,snow.forwardTime.xyz);
    if(depth<0.24 || opacity<0.006) return;

    vec2 vs=vec2(dot(delta,snow.rightFocal.xyz),-dot(delta,snow.upStorm.xyz));
    if(abs(vs.x)*snow.rightFocal.w>(depth+0.12)*snow.eyeAspect.w ||
       abs(vs.y)*snow.rightFocal.w>depth+0.12) return;
    float scale=mix(fine?0.0065:0.009,fine?0.018:0.031,pow(randSnow(seed+3u),1.65));
    vec2 windSpeed=winterWindAxis()*snow.cover.y*coupling;
    // Project the derivative of the same world-space path, including local flutter.
    vec3 velocity=vec3(windSpeed.x+0.609*cos(phase+t*2.1),
                       -fallRate-0.1755*sin(phase+t*1.35),
                       windSpeed.y-0.4564*sin(phase+t*1.63));
    // Align the streak with projected world velocity, including perspective.
    float zSpeed=dot(velocity,snow.forwardTime.xyz);
    vec2 speed=vec2(dot(velocity,snow.rightFocal.xyz),-dot(velocity,snow.upStorm.xyz));
    vec2 projected=speed-vs*zSpeed/depth;
    vec2 along=normalize(projected+vec2(0.0001,0.0001));
    vec2 normal=vec2(along.y,-along.x);
    uv=corners[gl_VertexIndex];
    vec2 corner=scale*(normal*uv.x+along*uv.y*(1.03+min(3.4,length(velocity)*0.42)*mix(0.65,1.15,randSnow(seed+25u))));
    vec2 clip=(vs+corner)*snow.rightFocal.w/vec2(snow.eyeAspect.w,1);
    gl_Position=vec4(clip,0.5*depth,depth);
    viewDepth=depth;
    style=vec2(opacity,randSnow(seed+53u));
}
