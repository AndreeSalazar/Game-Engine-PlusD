#version 450
layout(binding=1) uniform sampler2D groundColor;
layout(binding=2) uniform sampler2D groundSurface;
layout(location = 0) in vec3 surface_normal;
layout(location = 1) in float altitude;
layout(location=2) flat in float surface_type;
layout(location=3) in vec2 local_xz;
layout(location = 0) out vec4 target;
#ifdef PLUSD_PLANAR
layout(depth_greater) out float gl_FragDepth;
vec4 geometry, motion, sceneLight;
#else
layout(location = 1) out vec4 geometry;
layout(location = 2) out vec4 motion;
layout(location = 3) out vec4 sceneLight;
#endif
layout(location = 11) in vec4 surfaceMotion;
layout(location=7) in vec3 viewNormal;
layout(location=8) flat in mat3 worldToView;

layout(location=4) in vec3 ray;
layout(location=5) in vec3 tint;
layout(location=6) in float ribbon_side;
layout(push_constant) uniform Clock { layout(offset=0) vec4 eye; layout(offset=64) float seconds; float material_view; layout(offset=76) float waterLevel; layout(offset=108) uint lightDir; uint keyCloud; uint skyAmbient; float strength; float ev; } clock_data;
bool hasCycle() { return clock_data.lightDir!=0u; }
vec3 lightDirection() { return hasCycle()?normalize(unpackUnorm4x8(clock_data.lightDir).xyz*2.0-1.0):normalize(vec3(-0.44,0.29,-0.85)); }
vec3 keyLight() { return hasCycle()?unpackUnorm4x8(clock_data.keyCloud).rgb*clock_data.strength:vec3(1.0); }
vec3 skyLight() { vec4 s=unpackUnorm4x8(clock_data.skyAmbient); return hasCycle()?s.rgb*(5.0*s.a):vec3(1.0); }
float hash(vec2 p) {
    vec3 h = fract(p.xyx * 0.1031);
    h += dot(h, h.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}

float precipitation(){return float(clock_data.lightDir>>27)/5.0;}

// Radial gradients in overlapping cells give falling rain independent impact times.
vec2 rainSlopes(vec2 metres) {
    vec2 grid=metres*4.0;
    float resolved=1.0-smoothstep(0.08,0.4,max(length(dFdx(grid)),length(dFdy(grid))));
    vec2 tilt=vec2(0.0);
    for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){
        vec2 cell=floor(grid)+vec2(x,y);
        vec2 centre=cell+vec2(hash(cell+2.0),hash(cell+17.0));
        vec2 d=grid-centre;
        float radius=length(d);
        float age=fract(clock_data.seconds*1.37+hash(cell+4.0));
        float wave=radius-age*0.85;
        float envelope=exp(-95.0*wave*wave)*smoothstep(0.0,0.09,age)*(1.0-age);
        tilt+=d/max(radius,0.001)*cos(wave*32.0)*envelope;
    }
    return tilt*resolved*0.04;
}

float noise2(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f*f*(3.0-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),
               mix(hash(i+vec2(0,1)),hash(i+1.0),f.x),f.y);
}

// Average sub-pixel noise towards its mean to avoid sparkling in motion.
float groundNoise(vec2 p) {
    float footprint=max(length(dFdx(p)),length(dFdy(p)));
    return mix(noise2(p),0.5,smoothstep(0.32,1.0,footprint));
}

// Convert a small surface-height field to a shading normal in world space.
vec3 detailNormal(vec3 n, float height, vec3 dx, vec3 dy) {
    vec3 tx=cross(dy,n), ty=cross(n,dx);
    float det=dot(dx,tx);
    if(abs(det)<1e-9) return n;
    return normalize(n-(dFdx(height)*tx+dFdy(height)*ty)/det);
}

float dielectricSpec(vec3 n, vec3 view, vec3 sun, float roughness) {
    vec3 halfDir=sun+view;
    float nh=clamp(dot(n,halfDir/max(length(halfDir),0.001)),0.0,1.0);
    float nv=max(dot(n,view),0.001), nl=max(dot(n,sun),0.001);
    float alpha2=pow(roughness,4.0);
    float denom=nh*nh*(alpha2-1.0)+1.0;
    float distribution=alpha2/(3.141593*denom*denom);
    float visibility=0.5/(nl*sqrt(nv*nv*(1.0-alpha2)+alpha2)
                         +nv*sqrt(nl*nl*(1.0-alpha2)+alpha2));
    float vh=clamp(dot(view,halfDir/max(length(halfDir),0.001)),0.0,1.0);
    return distribution*visibility*(0.04+0.96*pow(1.0-vh,5.0));
}
#include "sondas.glsl"
#include "materials/muelle.glsl"
#include "materials/vegetacion.glsl"
#include "materials/suelo.glsl"

#include "atmosfera.glsl"
#include "niebla.glsl"

#include "../water/costa.glsl"

void main() {
#ifdef PLUSD_PLANAR
    gl_FragDepth=gl_FragCoord.z;
#endif
    geometry=vec4(normalize(viewNormal),1.0/gl_FragCoord.w);
    motion=surfaceMotion;
    sceneLight=vec4(0.0);
    vec3 direction = normalize(ray);
    if (surface_type == 2.0) {
        geometry=vec4(0);
        vec3 skyColor=sky(clock_data.eye.xyz,direction,14);
        skyColor=hazeSky(skyColor,direction,clock_data.eye.y,clock_data.waterLevel,
                         clock_data.lightDir,skyLight(),keyLight(),lightDirection());
        target=vec4(skyColor,2.0);
#ifndef PLUSD_PLANAR
        if(clock_data.material_view==11.0) target=vec4(0.0,0.0,0.0,-1.0);
#endif
        return;
    }
#ifdef PLUSD_PLANAR
    if(surface_type==1.0 || altitude<clock_data.waterLevel) {
        // A depth of one fails LESS against the cleared reflection target.
        gl_FragDepth=1.0;
        target=vec4(0.0);
        return;
    }
#endif
    vec3 sun = lightDirection();
    float direct = cloudSunAtSurface(vec3(local_xz.x,altitude,local_xz.y),sun);
    vec3 color;
    vec3 localDirect = vec3(0.0);
    if (surface_type == 1.0) {
        vec3 waterNormal;
        float subpixelWaves;
        color=shadeCoastalWater(vec3(local_xz.x,altitude,local_xz.y),max(surface_normal.y,0.0),direction,sun,direct,waterNormal,sceneLight,subpixelWaves);
        geometry.xyz=worldToView*waterNormal;
        motion.xy=(worldToView*(waterNormal-vec3(0.0,1.0,0.0))).xy;
        // Water alone stores its unresolved wave footprint in motion.z. Its
        // temporal history is disabled; compose uses this to filter reflections.
        motion.z=subpixelWaves;
    } else if(surface_type==11.0 || surface_type==8.0) {
        // Madera and pier planks share the packed world-aligned PBR atlas.
        color=shadePier(vec3(local_xz.x,altitude,local_xz.y),normalize(surface_normal),tint,
                        -direction,sun,direct,sceneLight.rgb,localDirect);
        sceneLight.rgb+=localDirect;
    } else if(surface_type==14.0) {
        color=shadePalmBark(vec3(local_xz.x,altitude,local_xz.y),normalize(surface_normal),
                            tint,-direction,sun,direct,sceneLight.rgb,localDirect);
        sceneLight.rgb+=localDirect;
    } else if(surface_type==10.0 && tint.g>1.15*tint.r) {
        vec3 n=normalize(surface_normal);
        geometry.xyz=worldToView*(dot(n,direction)>0.0?-n:n);
        color=shadeFoliage(vec3(local_xz.x,altitude,local_xz.y),n,tint,-direction,sun,direct,
                           sceneLight.rgb,localDirect);
        sceneLight.rgb+=localDirect;
    } else if(surface_type>=8.0 && surface_type<=10.0) {
        vec3 n=normalize(surface_normal);
        vec3 geometric=n;
        bool wood=surface_type!=9.0;
        vec2 metres=vec2(local_xz.x+local_xz.y*0.37,local_xz.y-local_xz.x*0.21+altitude*0.79);
        float grain=wood?groundNoise(metres*vec2(48.0,3.5)):groundNoise(metres*19.0);
        float pores=groundNoise(metres*61.0);
        float broad=groundNoise(metres*vec2(3.7,2.2));
        float height=wood?0.0022*grain+0.0006*pores:0.0025*grain+0.0011*pores;
        n=detailNormal(n,height,dFdx(ray),dFdy(ray));
        float sunDot=dot(n,sun);
        float light=max(0.0,sunDot);
        float wet=precipitation()*smoothstep(0.35,0.8,geometric.y);
        float cavity=mix(0.69,1.0,smoothstep(0.16,0.76,0.65*grain+0.35*pores));
        vec3 albedo=tint*(0.67+0.28*grain+0.29*broad)*mix(1.0,0.68,wet);
        vec3 ambient=mix(vec3(0.21,0.17,0.11),vec3(0.46,0.52,0.61),0.5+0.5*n.y);
        float roughness=mix((wood?0.54:0.75)+0.1*(grain-0.5),0.31,wet);
        float spec=dielectricSpec(n,-direction,sun,roughness);
        sceneLight.rgb=albedo*ambient*skyLight()*cavity;
        color=sceneLight.rgb
            +(albedo+vec3(spec))*light*direct*keyLight();
        localDirect=sampleLocalLights(vec3(local_xz.x,altitude,local_xz.y),n,-direction,
                                      albedo,roughness);
        color+=localDirect;
        sceneLight.rgb+=localDirect;
    } else if (surface_type >= 3.0 && surface_type < 7.0) {
        vec3 n = normalize(surface_normal);
        float diffuse = max(dot(n,sun),0.0);
        float highlight = pow(max(dot(reflect(-sun,n),-direction),0.0),48.0);
        vec3 hemi=mix(vec3(0.16,0.12,0.10),vec3(0.47,0.55,0.64),0.5+0.5*n.y);
        vec3 halfVector=normalize(sun-direction);
        vec3 skinDiffuse=vec3(diffuse);
        if(surface_type==4.0) { // skin: wrapped direct light and broad, warm scatter
            // Wider angular response for red than blue at the light terminator.
            vec3 wrap=vec3(0.43,0.24,0.12);
            if (clock_data.material_view!=5.0)
                skinDiffuse=clamp((dot(n,sun)+wrap)/(1.0+wrap),0.0,1.0);
            float nh=max(dot(n,halfVector),0.0);
            highlight=diffuse*(0.23*pow(nh,22.0)+0.32*pow(nh,80.0));
        } else if(surface_type==3.0) { // Fabric fibres scatter at grazing angles.
            float grazing=pow(1.0-clamp(dot(n,-direction),0.0,1.0),3.0);
            highlight=diffuse*(0.09*pow(max(dot(n,halfVector),0.0),8.0)+0.38*grazing);
        } else if(surface_type==5.0) { // eyes: tight corneal highlight
            highlight=3.2*pow(max(dot(n,halfVector),0.0),155.0);
        } else if(surface_type==6.0) { // hair ribbons are double-sided
            float strandLight=abs(dot(n,sun));
            diffuse=0.28+0.72*strandLight;
            // Follow the deformed strip along a line of constant ribbon width.
            vec3 strand = dFdx(ray)*dFdy(ribbon_side) - dFdy(ray)*dFdx(ribbon_side);
            float strandLength = length(strand);
            if (strandLength > 1e-8) {
                float along = dot(strand/strandLength, halfVector);
                float across = max(1.0 - along*along, 0.0);
                float footprint=clamp(fwidth(along),0.0,0.5);
                float exponent=18.0/(1.0+18.0*footprint*footprint);
                highlight=(0.58*sqrt(exponent/18.0)*pow(across,exponent)+0.16*pow(across,4.0))*strandLight;
            } else {
                highlight = 0.0;
            }
        }
        // Character lighting calibration: SixNG daylight, sunny 16:00.
        const vec3 keyColor=vec3(1.0,0.980393,0.932444)*0.946757;
        vec3 lighting=hemi*skyLight()+direct*(surface_type==4.0?skinDiffuse:vec3(diffuse))*(hasCycle()?keyLight():keyColor);
        vec3 specular=keyLight()*vec3(0.20,0.18,0.16)*direct*highlight;
        sceneLight.rgb=tint*hemi*skyLight();
        if(surface_type==4.0) sceneLight.a=direct*highlight;
        color=tint*lighting+specular;
        float localRoughness=surface_type==5.0?0.12:(surface_type==4.0?0.46:
                             (surface_type==6.0?0.40:0.72));
        localDirect=sampleLocalLights(vec3(local_xz.x,altitude,local_xz.y),n,-direction,
                                      tint,localRoughness);
        color+=localDirect;
        sceneLight.rgb+=localDirect;
#ifndef PLUSD_PLANAR
        int mode=int(clock_data.material_view);
        if(mode>=1 && mode<=4) {
            if(mode==1) target=vec4(tint,1.0);
            if(mode==2) target=vec4(n*0.5+0.5,1.0);
            if(mode==3) target=vec4(lighting,1.0);
            if(mode==4) target=vec4(specular,1.0);
            target.a=-1.0;
            return;
        }
#endif
    } else {
        vec3 n = normalize(surface_normal);
        vec3 face=cross(dFdx(ray),dFdy(ray));
        face*=sign(dot(face,n));
        if(dot(face,face)>1e-14) geometry.xyz=worldToView*normalize(face);
        vec2 lightingScale=vec2(1.0);
        if(surface_type==7.0) lightingScale=vec2(tint.r,hasCycle()?1.0:tint.g);
        color=shadeGround(vec3(local_xz.x,altitude,local_xz.y),n,-direction,sun,direct,
                          lightingScale,sceneLight.rgb,localDirect);
        sceneLight.rgb+=localDirect;
    }
    vec3 probeLight=vec3(0.0);
    if(surface_type!=1.0){
        probeLight=sampleIrradiance(vec3(local_xz.x,altitude,local_xz.y),
                                    normalize(surface_normal),sceneLight.rgb);
        color+=probeLight;
        sceneLight.rgb+=probeLight;
    }
#ifndef PLUSD_PLANAR
    if(clock_data.material_view==11.0){
        target=vec4(1.0-exp(-9.0*probeLight),-1.0);
        return;
    }
#endif
    float distance=length(ray);
    float origin=clock_data.eye.y;
#ifdef PLUSD_PLANAR
    // Only shade the leg from the water plane to the reflected surface.
    distance*=clamp((altitude-clock_data.waterLevel)/max(altitude-origin,0.001),0.0,1.0);
    origin=clock_data.waterLevel;
#endif
    float haze=coastalFog(origin,altitude,distance,clock_data.waterLevel,clock_data.lightDir);
    vec3 air=coastalAirlight(skyLight(),keyLight(),dot(direction,sun),sun.y,clock_data.waterLevel);
    if(surface_type==1.0) sceneLight.a*=1.0-haze;
    else sceneLight*=1.0-haze;
    target = vec4(mix(color,air,haze),surface_type);
}
