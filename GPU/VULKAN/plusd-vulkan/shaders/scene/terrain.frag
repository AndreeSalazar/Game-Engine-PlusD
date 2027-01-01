#version 450
#ifdef PLUSD_ATLAS_ONLY
// scene::opaque_voxels verifies the whole mesh before selecting this variant.
layout(early_fragment_tests) in;
#endif
layout(binding=1) uniform sampler2D groundColor;
layout(binding=2) uniform sampler2D groundSurface;
layout(binding=5) uniform sampler2D characterColor;
layout(binding=6) uniform sampler2D characterSurface;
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
#ifdef PLUSD_RVS_LIVE
layout(location = 4) out uvec4 rvsGuide;
#include "rvs-guide.glsl"
#elif defined(PLUSD_CINE_FILTER)
layout(location = 4) out vec4 pathAux;
#endif
#endif
layout(location = 11) in vec4 surfaceMotion;
layout(location=7) in vec3 viewNormal;
layout(location=8) flat in mat3 worldToView;

layout(location=4) in vec3 ray;
layout(location=5) in vec3 tint;
layout(location=6) in float ribbon_side;
layout(location=12) in vec3 material_uv;
layout(location=13) flat in vec4 actorAnchor;
layout(push_constant) uniform Clock { layout(offset=0) vec4 eye; layout(offset=64) float seconds; float material_view; layout(offset=76) float waterLevel; layout(offset=108) uint lightDir; uint keyCloud; uint skyAmbient; float strength; float ev; } clock_data;
bool hasCycle() { return clock_data.lightDir!=0u; }
vec3 lightDirection() { return hasCycle()?normalize(unpackUnorm4x8(clock_data.lightDir).xyz*2.0-1.0):normalize(vec3(-0.44,0.29,-0.85)); }
vec3 keyLight() { return hasCycle()?unpackUnorm4x8(clock_data.keyCloud).rgb*clock_data.strength:vec3(1.0); }
vec3 skyLight() { vec4 s=unpackUnorm4x8(clock_data.skyAmbient); return hasCycle()?s.rgb*(5.0*s.a):vec3(1.0); }
#include "weather-field.glsl"

float precipitation(){return float((clock_data.lightDir>>27)&7u)/5.0;}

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

// A surface cannot reflect direct light to a viewer below its shading hemisphere.
 // Keep author roughness (including polished metals), with a numerical floor only.
vec3 materialFresnel(float cosine, vec3 f0) {
    vec3 reflectance=clamp(f0,vec3(0.0),vec3(1.0));
    return reflectance+(1.0-reflectance)*pow(1.0-clamp(cosine,0.0,1.0),5.0);
}
vec3 materialTransmission(float cosine, vec3 f0) {
    return 1.0-materialFresnel(cosine,f0);
}
vec3 materialSpec(vec3 n, vec3 view, vec3 sun, float roughness, vec3 f0) {
    float nv=dot(n,view), nl=dot(n,sun);
    vec3 halfDir=sun+view;
    float halfLength=length(halfDir);
    if(nv<=0.0 || nl<=0.0 || halfLength<=0.001) return vec3(0.0);
    nv=max(nv,0.001); nl=max(nl,0.001);
    vec3 h=halfDir/halfLength;
    float nh=clamp(dot(n,h),0.0,1.0);
    float alpha2=pow(clamp(roughness,0.045,1.0),4.0);
    float denom=max(nh*nh*(alpha2-1.0)+1.0,alpha2);
    float distribution=alpha2/(3.141593*denom*denom);
    float visibility=0.5/(nl*sqrt(nv*nv*(1.0-alpha2)+alpha2)
                         +nv*sqrt(nl*nl*(1.0-alpha2)+alpha2));
    float vh=clamp(dot(view,h),0.0,1.0);
    return distribution*visibility*materialFresnel(vh,f0);
}
float dielectricSpec(vec3 n, vec3 view, vec3 sun, float roughness) {
    return materialSpec(n,view,sun,roughness,vec3(0.04)).r;
}
#include "sondas.glsl"
#include "materials/personaje_base.glsl"
#include "materials/personaje_piel.glsl"
#include "materials/personaje_tela.glsl"
#include "materials/personaje_ojos.glsl"
#include "materials/personaje_cabello.glsl"
#include "materials/personaje_dispatch.glsl"
#include "materials/muelle.glsl"
#include "materials/vegetacion.glsl"
#include "materials/suelo.glsl"
#include "materials/winter-wind.glsl"
#include "materials/winter-look.glsl"
#include "materials/nieve.glsl"
#ifdef PLUSD_SOFTWARE_RT
#include "software-ray.glsl"
#include "cine-emission.glsl"
#endif
#include "materials/props-nieves.glsl"
#include "materials/world-atlas.glsl"
#include "materials/refugio-madera.glsl"
#include "materials/refugio-intemperie.glsl"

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
#ifdef PLUSD_RVS_LIVE
    rvsGuide=uvec4(0);
#elif defined(PLUSD_CINE_FILTER)
    pathAux=vec4(0.);
#endif
    vec3 direction = normalize(ray);
#ifdef PLUSD_SOFTWARE_RT
    // Uniform packet flag and derivatives before receiver-dependent branches.
    float rtFootprint=0.0;
    if(swrtEnabled() && (swrt.words[8]&64u)!=0u)
        rtFootprint=max(length(dFdx(ray)),length(dFdy(ray)));
#endif
    // Compute before material-dependent branches so quad derivatives remain defined.
    localShadowGeometryNormal=normalize(surface_normal);
    if(probeData.localShadow[0].w>0.0){
        vec3 face=cross(dFdx(ray),dFdy(ray));
        if(dot(face,face)>1e-14)
            localShadowGeometryNormal=normalize(face)*(dot(face,surface_normal)<0.0?-1.0:1.0);
    }
#ifndef PLUSD_ATLAS_ONLY
    if (surface_type == 2.0) {
        geometry=vec4(0);
        vec3 skyColor=sky(clock_data.eye.xyz,direction,14);
        skyColor=hazeSky(skyColor,direction,clock_data.eye.y,clock_data.waterLevel,
                         clock_data.lightDir,skyLight(),keyLight(),lightDirection());
        target=vec4(skyColor,2.0);
#ifndef PLUSD_PLANAR
        if(clock_data.material_view==11.0 || clock_data.material_view==15.0 || clock_data.material_view==17.0)
            target=vec4(0.0,0.0,0.0,-1.0);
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
#endif
    vec3 sun = lightDirection();
    float direct = cloudSunAtSurface(vec3(local_xz.x,altitude,local_xz.y),sun);
    // An overcast front suppresses just the distant key. The refuge lamp stays warm.
    direct*=1.0-0.37*probeData.winterWeather.x;
    vec3 color;
    vec3 localDirect = vec3(0.0);
#ifndef PLUSD_ATLAS_ONLY
    if (surface_type == 1.0) {
        vec3 waterNormal;
        float subpixelWaves;
        color=shadeCoastalWater(vec3(local_xz.x,altitude,local_xz.y),max(surface_normal.y,0.0),direction,sun,direct,waterNormal,sceneLight,subpixelWaves);
        geometry.xyz=worldToView*waterNormal;
        motion.xy=(worldToView*(waterNormal-vec3(0.0,1.0,0.0))).xy;
        // Water alone stores its unresolved wave footprint in motion.z. Its
        // temporal history is disabled; compose uses this to filter reflections.
        motion.z=subpixelWaves;
    } else if(surface_type==438.0) {
        // Authored constant Principled channels; no procedural generic-stone grain.
        vec3 n=normalize(surface_normal);
        vec3 p=vec3(local_xz.x,altitude,local_xz.y);
        float roughness=clamp(material_uv.x,0.045,1.0);
        float metal=clamp(material_uv.y,0.0,1.0);
        vec3 albedo=clamp(tint,vec3(0.0),vec3(1.0));
        vec3 diffuse=albedo*(1.0-metal);
#ifdef PLUSD_RVS_LIVE
        uint face=uint(actorAnchor.y)|(uint(actorAnchor.z)<<16u);
        bool protect=gl_FragCoord.x>=638. && gl_FragCoord.x<643.;
        rvsGuide=rvsPackGuide(worldToView*n,geometry.w,diffuse,face,protect);
#endif
        vec3 f0=mix(vec3(clamp(material_uv.z,0.0,1.0)),albedo,metal);
        vec3 v=-direction;
        vec3 halfVec=normalize(v+sun+vec3(1e-6));
        vec3 fresnel=f0+(1.0-f0)*pow(1.0-clamp(dot(v,halfVec),0.0,1.0),5.0);
        vec3 key=(diffuse*(1.0-fresnel)+materialSpec(n,v,sun,roughness,f0))
            *max(dot(n,sun),0.0)*direct*keyLight();
        vec3 reflected=reflect(-v,n);
        vec3 hemispheric=mix(vec3(.14,.15,.19),vec3(.56,.64,.76),clamp(.5+.5*n.y,0.,1.));
        vec3 environment=skyLight()*mix(vec3(.09,.12,.17),vec3(.65,.76,1.0),smoothstep(-.10,.50,reflected.y));
        float graze=pow(1.0-clamp(dot(n,v),0.0,1.0),5.0);
        vec3 skySpec=environment*mix(f0,vec3(1.0),graze)*(1.0-roughness)*0.48;
        sceneLight.rgb=diffuse*skyLight()*hemispheric+skySpec;
#ifndef PLUSD_PLANAR
        int rvsView=int(clock_data.material_view);
        if(rvsView>=36 && rvsView<=42){
            // Direct diffuse only: no specular or stochastic contribution.
            vec3 directDiffuse=diffuse*(1.0-fresnel)*max(dot(n,sun),0.0)*direct*keyLight();
            uint face=uint(actorAnchor.x);
            vec3 encoded=vec3(0.);
            if(face>0u && face<262144u) {
                if(rvsView==36 || rvsView>=40) {
                    // The authored fixture has no winter/studio/service light effects.
                    // Preserve the point/area direct diffuse term, zero spec weight.
                    vec3 localDiffuse=sampleLocalLightsWithF0(p,n,v,diffuse,roughness,false,0.0,f0);
                    vec3 s=max(directDiffuse+localDiffuse,vec3(0.))*256.;
                    vec3 mapped=s/(1.+s);
                    if(rvsView==36) encoded=mapped;
                    else {
                        uint value=uint(round(clamp(mapped[rvsView-40],0.,1.)*262143.));
                        encoded=vec3(value&63u,(value>>6u)&63u,(value>>12u)&63u)/63.;
                    }
                } else if(rvsView==37) {
                    encoded=vec3(face&63u,(face>>6u)&63u,(face>>12u)&63u)/63.;
                } else if(rvsView==38) {
                    encoded=normalize(worldToView*n)*.5+.5;
                } else {
                    uint d=uint(round(clamp(geometry.w/(geometry.w+10.),0.,1.)*262143.));
                    encoded=vec3(d&63u,(d>>6u)&63u,(d>>12u)&63u)/63.;
                }
            }
            target=vec4(encoded,-1.);
            return;
        }
#endif
#ifdef PLUSD_SOFTWARE_RT
        // Opt-in geometric emitter estimator, not a screen-space lookup.
        sceneLight.rgb+=cineEmitterLight(p,n,diffuse);
        // Experimental actual secondary diffuse path, not screen-space reuse.
#ifdef PLUSD_CINE_PATH
        vec3 pathSignal=vec3(0.);
        if(roughness>=0.35 && metal<0.55)
            pathSignal=cineDiffuseBounce(p,n,diffuse,rtFootprint);
        sceneLight.rgb+=pathSignal;
#ifdef PLUSD_CINE_FILTER
        if(clock_data.material_view==0.0 && roughness>=.35 && metal<.55) pathAux=vec4(pathSignal,1.);
#endif
        // Diagnostic only: expose the signal independently of material/lighting.
        // Encoded HDR using a reversible rational mapping before sRGB output.
        int pathView=int(clock_data.material_view);
        if(pathView>=32 && pathView<=35){
            vec3 signal=max(pathSignal,vec3(0.))*4.;
            vec3 guideNormal=normalize(worldToView*n);
            float depth=geometry.w;
            if(pathView==32) target=vec4(signal/(1.+signal),-1.);
            if(pathView==33) target=vec4(guideNormal*.5+.5,-1.);
            if(pathView==34) target=vec4(vec3(depth/(depth+10.)),-1.);
            if(pathView==35) target=vec4(diffuse,-1.);
            return;
        }
#else
        if(roughness>=0.35 && metal<0.55)
            sceneLight.rgb+=cineDiffuseBounce(p,n,diffuse,rtFootprint);
#endif
#endif
        localDirect=sampleLocalLightsWithF0(p,n,v,diffuse,roughness,false,1.0,f0);
        color=sceneLight.rgb+localDirect+key;
        sceneLight.rgb+=localDirect;
        geometry.xyz=worldToView*n;
        // Material 438 is static: its motion attachment is explicitly tagged
        // to transport the exact diffuse albedo, not a lighting-dependent proxy.
        motion=vec4(diffuse,-1.0);
#ifndef PLUSD_PLANAR
        int mode=int(clock_data.material_view);
        if(mode==1 || mode==2 || mode==3 || mode==4){
            if(mode==1) target=vec4(albedo,-1.);
            if(mode==2) target=vec4(n*.5+.5,-1.);
            if(mode==3) target=vec4(diffuse,-1.);
            if(mode==4) target=vec4(vec3(roughness,metal,material_uv.z),-1.);
            return;
        }
#endif
    } else
#endif
    if(surface_type==437.0) {
        vec3 n=normalize(surface_normal);
        float rtWeight;
        color=shadeWorldAtlas(vec3(local_xz.x,altitude,local_xz.y),n,material_uv,-direction,
                              sun,direct,sceneLight.rgb,localDirect,sceneLight.a,rtWeight);
        // Layer 437 is static: this tagged value is not motion or a water footprint.
        if(rtWeight>=0.0) motion=vec4(0.,0.,rtWeight,-3.);
        geometry.xyz=worldToView*n;
        sceneLight.rgb+=localDirect;
    } else if(surface_type==436.0) {
        color=tint;
        sceneLight.rgb=tint;
#ifndef PLUSD_ATLAS_ONLY
    } else if(surface_type==439.0) {
        // Animated organic finish. Rest-space coordinates are authored by the
        // moving model, so the vascular pattern stays attached to the jaw.
        vec3 p=vec3(local_xz.x,altitude,local_xz.y);
        vec3 n=normalize(surface_normal);
        vec3 q=material_uv;
        float a=q.x*2.4+q.y*1.15+1.7*sin(q.z*1.4)+0.45*sin(q.y*3.1);
        float b=q.z*2.8-q.y*.87+1.5*sin(q.x*1.7)+0.4*cos(q.y*2.6);
        float footprint=max(fwidth(a),fwidth(b));
        float edge=min(abs(sin(a)),abs(sin(b)));
        float vein=(1.-smoothstep(.035,.16+min(.24,footprint),edge))*(1.-smoothstep(.38,1.5,footprint));
        float grain=groundNoise(q.xz*5.+q.y*vec2(.8,1.4));
        n=detailNormal(n,.0028*vein+.0016*grain,dFdx(p),dFdy(p));
        vec3 albedo=tint*(.72+.22*grain);
        vec3 glow=vec3(1.08,.024,.08)*vein*(.78+.22*sin(clock_data.seconds*5.));
        float roughness=.23+.13*grain;
        vec3 ambient=skyLight()*mix(vec3(.22,.17,.20),vec3(.47,.49,.55),clamp(.5+.5*n.y,0.,1.));
        localDirect=sampleLocalLights(p,n,-direction,albedo,roughness,false);
        sceneLight.rgb=albedo*ambient+localDirect+glow;
        color=sceneLight.rgb+(albedo+vec3(dielectricSpec(n,-direction,sun,roughness)))*max(0.,dot(n,sun))*direct*keyLight();
        geometry.xyz=worldToView*n;
    } else if(surface_type==29.0) {
        // Soft powder uses world grain instead of the old prop texture's repeated embossing.
        vec3 p=vec3(local_xz.x,altitude,local_xz.y);
        vec3 n=normalize(surface_normal);
        vec2 q=vec2(p.x*0.82+p.z*0.57,p.z*0.82-p.x*0.57);
        float drift=groundNoise(q*1.37)+0.45*groundNoise(q*3.8+vec2(3.7,-4.5));
        float grain=groundNoise(q*24.0+vec2(p.y*5.1,-p.y*8.3));
        float relief=0.007*drift+0.0013*grain;
        if(nievesPracticals()) relief+=shelteredPowder(p,q,n,grain);
        n=detailNormal(n,relief,dFdx(p),dFdy(p));
        float fresh=smoothstep(0.0,28.0,probeData.winterWeather.y);
        vec3 powder=tint*vec3(0.74,0.80,0.88)*(0.85+0.105*drift+0.045*grain+0.07*fresh);
        vec3 sky=skyLight()*mix(vec3(0.29,0.33,0.39),vec3(0.47,0.51,0.57),max(n.y,0.0));
        if(nievesPracticals()){
            float clumps=smoothstep(0.32,0.77,grain);
            float lee=smoothstep(0.16,0.78,n.y);
            powder*=mix(vec3(0.86,0.91,0.99),vec3(1.07,1.06,1.04),mix(0.28,clumps,lee));
        }
        localDirect=sampleLocalLights(p,n,-direction,powder,0.94,false)*0.58;
        sceneLight.rgb=powder*sky+localDirect;
        color=sceneLight.rgb+powder*keyLight()*direct*(0.07+0.71*max(dot(n,sun),0.0));
    } else if(surface_type==28.0) {
        // Opaque frosted glazing lit from a warm interior. Local spill is authored separately.
        vec2 uv=fract(material_uv.xy);
        float border=min(min(uv.x,1.0-uv.x),min(uv.y,1.0-uv.y));
        float clear=smoothstep(0.0,0.28,border);
        vec3 p=vec3(local_xz.x,altitude,local_xz.y);
        float frost=groundNoise(p.xy*13.0)*0.49+groundNoise(p.xy*39.0)*0.51;
        float curtain=smoothstep(0.20,0.87,0.54+0.26*sin(uv.x*18.0+0.41)+0.12*frost);
        color=tint*(0.82+0.61*clear+0.21*curtain)+vec3(0.13,0.19,0.29)*(1.0-clear)*frost;
        if(nievesPracticals()){
            vec3 n=normalize(surface_normal);
            float graze=pow(1.0-abs(dot(n,-direction)),3.0);
            color=weatheredGlazing(p,clamp(material_uv.xy,vec2(0),vec2(1)),tint,graze);
        }
        sceneLight.rgb=color;
    } else if(surface_type>=425.0&&surface_type<=428.0){
        float stage=probeData.serviceLights[0].x;
        vec3 n=normalize(surface_normal);
        vec3 p=vec3(local_xz.x,altitude,local_xz.y);
        vec3 ambient=skyLight()*mix(0.34,0.57,clamp(0.5+0.5*n.y,0.0,1.0));
        if(surface_type==428.0){
            float wear=groundNoise(p.xz*31.0+p.y*vec2(21.0,-13.0));
            vec3 paint=tint;
            float roughness=0.84;
            bool enamel=nievesPracticals();
            if(enamel){
                vec2 finish=beaconEnamel(p,n,material_uv.xy,wear);
                paint=mix(tint*vec3(0.87,0.94,1.06),vec3(0.34,0.40,0.45),finish.x);
                roughness=finish.y;
            }
            localDirect=sampleLocalLightsWithSpec(p,n,-direction,paint,roughness,false,enamel?0.52:1.0);
            sceneLight.rgb=paint*ambient*(0.83+0.25*wear)+localDirect;
            color=sceneLight.rgb+paint*keyLight()*direct*max(dot(n,sun),0.0)*0.60;
        }else{
            bool bulb=surface_type==425.0;
            vec3 idle=bulb?vec3(0.0):vec3(0.51,0.10,0.027);
            float pulse=0.40+0.60*smoothstep(-0.25,0.7,sin(clock_data.seconds*10.0));
            vec3 start=bulb?vec3(0):vec3(0.95,0.36,0.055)*pulse;
            vec2 uv=material_uv.xy;
            float edge=min(min(uv.x,1.0-uv.x),min(uv.y,1.0-uv.y));
            float diffuser=0.72+0.28*smoothstep(0.0,0.24,edge);
            // Soft diffuser and a hairline dark bezel stay readable without bloom.
            float ribs=0.94+0.06*cos(uv.x*75.398)*(1.0-smoothstep(0.20,1.10,fwidth(uv.x)*75.398));
            vec3 on=vec3(0.36,1.36,1.03)*diffuser*ribs*(bulb?1.05:0.69);
            if(bulb && mod(probeData.winterMoonClock.w,8.0)>=4.0){
                // Mark the path without competing for the highest value in the shot.
                on*=mix(vec3(0.42,0.245,0.30),vec3(0.44,0.245,0.33),probeData.winterNight.z);
            }
            if(surface_type==427.0 && refugeStudioFocus()){
                // Three meter rows retain their own value even in monochrome.
                float bars=1.0-smoothstep(0.13,0.24,abs(fract(uv.y*3.0)-0.5));
                float limit=step(uv.x,0.86-0.18*floor(uv.y*3.0));
                float face=smoothstep(0.03,0.16,edge);
                on=mix(vec3(0.09,0.24,0.20),vec3(0.88,1.40,1.27),bars*limit*face);
                on*=0.78+0.22*max(0.0,dot(n,-direction));
            }
            vec3 emit=stage>=1.5?on:stage>=0.5?start:idle;
            sceneLight.rgb=tint*ambient*0.29+emit;
            color=sceneLight.rgb;
        }
    } else if(surface_type==431.0) {
        if(!refugeStudioDetail()) discard;
        vec3 p=vec3(local_xz.x,altitude,local_xz.y);
        vec3 n=normalize(surface_normal);
        vec3 l=normalize(refugeStudioCenter-(p-probeData.refugeOriginLamp.xyz));
        float rim=pow(1.0-max(0.0,dot(n,-direction)),2.0);
        float hit=max(0.0,dot(n,l));
        vec3 lit=refugeStudioReady()?refugeStudioColor*(0.32*hit*hit*rim+0.052*hit):vec3(0);
        color=tint*skyLight()*0.14+lit;
        sceneLight.rgb=color;
    } else if(surface_type==429.0 || surface_type==430.0) {
        bool lamp=surface_type==429.0;
        bool powered=refugeStudioReady();
        float facing=lamp?mix(0.45,1.0,max(-surface_normal.y,0.0)):1.0;
        float diffuser=refugeStudioFocus()?1.89:2.45;
        color=powered?(lamp?refugeStudioColor*(diffuser*facing):vec3(1.6,0.095,0.018)):tint*0.15;
        sceneLight.rgb=color;
    } else if(surface_type==433.0) {
        vec3 p=vec3(local_xz.x,altitude,local_xz.y);
        vec3 n=normalize(surface_normal);
        vec2 edge=min(material_uv.xy,1.0-material_uv.xy);
        float paint=mix(0.71,1.07,smoothstep(0.0,0.095,min(edge.x,edge.y)));
        vec3 albedo=tint*paint*(0.93+0.11*groundNoise(p.xz*57.0+p.y*vec2(30.0,43.0)));
        sceneLight.rgb=albedo*skyLight()*0.20+sampleLocalLightsWithSpec(p,n,-direction,albedo,0.52,false,0.43);
        color=sceneLight.rgb;
    } else if(surface_type==35.0) {
        float gain=probeData.refugeOriginLamp.w;
        vec3 q=vec3(local_xz.x,altitude,local_xz.y)-probeData.refugeOriginLamp.xyz;
        vec3 n=normalize(surface_normal);
        float y=clamp((q.y-1.51)/0.24,0.0,1.0);
        float core=exp(-11.0*(y-0.44)*(y-0.44));
        float rim=pow(1.0-abs(dot(n,-direction)),2.0);
        float ribs=0.93+0.07*cos(q.y*167.0)*(1.0-smoothstep(0.22,1.5,fwidth(q.y)*167.0));
        vec3 emission=mix(vec3(0.76,0.25,0.048),vec3(1.78,0.98,0.42),core);
        color=mix(vec3(0.085,0.066,0.048)*(0.80+0.20*rim),emission*ribs*(1.0-0.29*rim)
                  *(refugeStudioReady()?0.68:1.0),gain);
        sceneLight.rgb=color;
    } else if(surface_type==32.0) {
        color=shadeRefugeWood(vec3(local_xz.x,altitude,local_xz.y),normalize(surface_normal),
                              material_uv,-direction,sun,direct,sceneLight.rgb,localDirect);
        sceneLight.rgb+=localDirect;
    } else if(surface_type==38.0) {
        vec3 p=vec3(local_xz.x,altitude,local_xz.y);
        vec3 frost=vec3(1.85,0.96,0.47)*(0.82+0.16*groundNoise(vec2(p.x+p.z,p.y)*23.0));
        if(nievesPracticals() && dot(probeData.refugeDoor.zw,probeData.refugeDoor.zw)>0.5){
            vec3 q=p-probeData.refugeOriginLamp.xyz-vec3(0.96,2.86,2.70);
            vec3 n=normalize(surface_normal);
            float bottom=max(-n.y,0.0);
            float front=max(n.z,0.0);
            vec2 face=vec2(q.x/0.17,mix(q.y/0.095,q.z/0.11,bottom));
            float inset=1.0-smoothstep(0.68,0.87,max(abs(face.x),abs(face.y)));
            float glow=(0.79+0.34*exp(-2.7*dot(face,face)))*inset*max(0.91*bottom,0.53*front);
            vec3 casing=vec3(0.078,0.064,0.048)*(0.61+0.43*max(n.y,0.0));
            frost=casing+vec3(1.75,0.86,0.38)*glow;
        }
        color=frost;
        sceneLight.rgb=frost;
    } else if(surface_type==435.0) {
        color=weatheredDoor(vec3(local_xz.x,altitude,local_xz.y),material_uv,normalize(surface_normal),
                            -direction,sun,direct,tint,sceneLight.rgb,localDirect);
        sceneLight.rgb+=localDirect;
    } else if(surface_type==17.0 || surface_type==36.0 || surface_type==432.0 || surface_type==434.0) {
        color=shadeWinterProp(vec3(local_xz.x,altitude,local_xz.y),
            normalize(surface_normal),material_uv,-direction,sun,direct,surface_type==36.0,sceneLight.rgb,localDirect,sceneLight.a);
        sceneLight.rgb+=localDirect;
#ifdef PLUSD_SOFTWARE_RT
        if(clock_data.material_view==24.0 && swrtEnabled()){target=vec4(color,-1.0);return;}
#endif
        if(surface_type==434.0 && refugeStudioFocus() && refugeStudioReady()){
            // Roll off the brightest response of the aged paper smoothly,
            // preserving the ink and hue. Do not compress unrelated pixels.
            float y=dot(color,vec3(0.2126,0.7152,0.0722));
            float shoulder=0.29+0.19*(1.0-exp(-max(0.0,y-0.29)/0.19));
            float ratio=min(1.0,shoulder/max(y,0.00001));
            sceneLight.rgb*=ratio;
            color*=ratio;
        }
    } else if(surface_type==16.0) {
        vec3 coverage;
        color=shadeWinterSurface(vec3(local_xz.x,altitude,local_xz.y),
            normalize(surface_normal),-direction,sun,direct,clamp(tint.r,0.0,1.0),
            abs(material_uv.z-27.0)<0.25?vec2(0):clamp(tint.gb,0.0,1.0),
            abs(material_uv.z-31.0)<0.25?material_uv.x:0.0,
            isinf(clock_data.waterLevel)&&clock_data.waterLevel>0.0,sceneLight.rgb,localDirect,coverage);
#ifndef PLUSD_PLANAR
        if(probeData.winterMoonClock.w>=8.0){
            target=vec4(coverage.x*vec3(0.072,0.25,0.69)
                       +coverage.y*vec3(0.12,0.57,0.24)
                       +coverage.z*vec3(0.86,0.26,0.07),-1.0);
            return;
        }
#endif
        sceneLight.rgb+=localDirect;
    } else if(surface_type==15.0) {
        vec3 n=normalize(surface_normal);
        vec3 point=vec3(local_xz.x,altitude,local_xz.y);
        float detail=groundNoise(point.xz*22.0);
        vec3 albedo=tint*mix(0.87,1.04,detail);
        float occlusion=isinf(clock_data.waterLevel)&&clock_data.waterLevel>0.0
            ?winterContacts(point).x:0.0;
        sceneLight.rgb=albedo*vec3(0.53,0.62,0.75)*skyLight()*(1.0-occlusion);
        float spec=dielectricSpec(n,-direction,sun,0.73);
        localDirect=sampleLocalLights(point,n,-direction,albedo,0.73,false);
        color=sceneLight.rgb+(albedo+vec3(spec))*max(dot(n,sun),0.0)*direct*keyLight()+localDirect;
        sceneLight.rgb+=localDirect;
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
    } else if((surface_type>=8.0 && surface_type<=10.0) || (surface_type>=18.0 && surface_type<=25.0)) {
#else
    } else {
        const float surface_type=9.0;
#endif
        vec3 n=normalize(surface_normal);
        vec3 geometric=n;
        bool fragment=surface_type>=18.0;
        bool interior=(surface_type>=21.0 && surface_type<=23.0) || surface_type==25.0;
        bool wood=surface_type==8.0 || surface_type==10.0 || surface_type==19.0 || surface_type==22.0;
        bool metal=surface_type==20.0 || surface_type==23.0;
        bool stone=surface_type>=24.0;
        // Rest coordinates carry the fibres with the rigid piece instead of
        // sliding through it as it tumbles; local X follows the timber grain.
        vec3 p=fragment?material_uv:vec3(local_xz.x,altitude,local_xz.y);
        vec2 metres=wood?vec2(p.x,p.y*0.86+p.z*0.51)
                         :vec2(p.x+p.z*0.37,p.z-p.x*0.21+p.y*0.79);
        float range=length(ray);
        vec2 grainScale=wood?vec2(2.7,52.0):(stone?vec2(25.0,19.0):vec2(19.0));
        float grain=groundNoise(metres*grainScale);
        float pores=groundNoise(metres*(stone?73.0:61.0));
        float broad=groundNoise(metres*(wood?vec2(1.4,6.2):vec2(3.7,2.2)));
        if(wood){
            float phase=metres.y*146.0+broad*5.0+sin(metres.x*5.7)*1.6;
            float rings=0.5+0.5*sin(phase);
            rings=mix(rings,0.5,smoothstep(0.55,2.4,fwidth(phase)));
            grain=mix(grain,rings,0.63);
        }
        // Smooth distance LOD layered over derivative filtering. Fade the
        // micro-normal and colour together; the lamp itself still lights the surface.
        float grainLOD=1.0-smoothstep(8.0,24.0,range);
        float poreLOD=1.0-smoothstep(3.5,13.0,range);
        grain=mix(0.5,grain,grainLOD);
        pores=mix(0.5,pores,poreLOD);
        float height=wood?0.0022*grain+0.0006*pores:(stone?0.0037:0.0025)*grain+0.0011*pores;
        height*=interior?1.55:1.0;
        vec3 beam=probeData.eyeTorch.xyz;
        float cone=fragment?smoothstep(0.88,0.963,dot(direction,beam))
            *(1.0-smoothstep(7.0,17.0,range))*probeData.eyeTorch.w:0.0;
        float splinters=0.0;
        if(fragment && probeData.eyeTorch.w>0.0){
            vec2 uv=metres*(wood?vec2(6.0,89.0):vec2(57.0,57.0));
            splinters=(groundNoise(uv)-0.5)*poreLOD;
        }
        n=detailNormal(n,height,dFdx(ray),dFdy(ray));
        vec3 litNormal=detailNormal(geometric,height+splinters*(wood?0.0046:0.0028),dFdx(ray),dFdy(ray));
        float sunDot=dot(n,sun);
        float light=max(0.0,sunDot);
        float wet=precipitation()*smoothstep(0.35,0.8,geometric.y);
        float cavity=mix(0.69,1.0,smoothstep(0.16,0.76,0.65*grain+0.35*pores));
        vec3 albedo=tint*(0.67+0.28*grain+0.29*broad)*mix(1.0,0.68,wet);
        vec3 ambient=mix(vec3(0.21,0.17,0.11),vec3(0.46,0.52,0.61),0.5+0.5*n.y);
        float roughness=mix((interior?0.88:(metal?0.37:(wood?0.54:(stone?0.83:0.75))))+0.1*(grain-0.5),0.31,wet);
        if(surface_type>=18.0 && isinf(clock_data.waterLevel) && clock_data.waterLevel>0.0){
            SnowMarks marks=winterMarks(vec3(local_xz.x,altitude,local_xz.y),true);
            // Scatter some snow onto the low faces inside the ground footprint.
            // This is material coverage, not an extra shell or collider.
            float buried=clamp((marks.rut+0.60*marks.rim)*mix(0.62,1.0,broad),0.0,0.79);
            albedo=mix(albedo,vec3(0.48,0.57,0.68)*(0.82+0.25*broad),buried);
            roughness=mix(roughness,0.88,buried);
        }
        float spec=dielectricSpec(n,-direction,sun,roughness);
        sceneLight.rgb=albedo*ambient*skyLight()*cavity;
        color=sceneLight.rgb
            +(albedo+vec3(spec))*light*direct*keyLight();
        localDirect=sampleLocalLights(vec3(local_xz.x,altitude,local_xz.y),n,-direction,
                                      albedo,roughness,false);
        if(cone>0.0){
            // The emitter shares the eye; the opaque depth test seals the beam.
            float facing=max(dot(litNormal,-direction),0.0);
            float spark=min(dielectricSpec(litNormal,-direction,-direction,roughness),0.9);
            localDirect+=(albedo*(1.0+0.22*splinters)+vec3(spark*0.34))
                *vec3(1.0,0.91,0.72)*cone*facing*(13.0/(3.0+range*range));
        }
        color+=localDirect;
        sceneLight.rgb+=localDirect;
#ifndef PLUSD_ATLAS_ONLY
    } else if (surface_type >= 3.0 && surface_type < 7.0) {
        vec3 n = normalize(surface_normal);
        CharacterMaterial material;
        if (surface_type == 3.0)
            material = characterCloth(tint, 0.72, tint * 0.42, 0.18);
        else if (surface_type == 4.0)
            material = characterSkin(tint);
        else if (surface_type == 5.0)
            material = characterEye(tint, 0.12);
        else
            material = characterHair(tint, 0.40, 0.65);

        if (material.model == CHARACTER_HAIR && material_uv.z < -1.5) {
            float strandCode = -material_uv.z - 2.0;
            float clumpId = mod(strandCode, 512.0);
            float variantId = floor(strandCode / 512.0);
            float clumpTone = hash(vec2(clumpId + 1.0, variantId + 17.0));
            float strandFinish = hash(vec2(clumpId + 31.0, variantId + 101.0));
            material.baseColor *= mix(0.93, 1.06, clumpTone);
            material.diffuseColor = material.baseColor;
            material.fuzzColor = material.baseColor * 0.12;
            material.roughness = clamp(material.roughness + (strandFinish - 0.5) * 0.08,
                                       0.25, 0.65);
            material.anisotropy = clamp(material.anisotropy + (strandFinish - 0.5) * 0.10,
                                        0.50, 0.80);
        }

        if (material_uv.z > 0.0 && material.model != CHARACTER_HAIR) {
            float encodedMaterial = material_uv.z - 1.0;
            bool alphaMask = encodedMaterial >= 32.0;
            int materialIndex = int(mod(encodedMaterial, 32.0));
            vec2 tile = vec2(float(materialIndex % 4), float(materialIndex / 4)) * 0.25;
            const float tileGutter = 16.0 / 2048.0;
            const float tileInterior = 480.0 / 2048.0;
            vec2 atlasUv = tile + tileGutter + fract(material_uv.xy) * tileInterior;
            vec2 atlasDx = dFdx(material_uv.xy) * tileInterior;
            vec2 atlasDy = dFdy(material_uv.xy) * tileInterior;
            vec4 baseSample = textureGrad(characterColor, atlasUv, atlasDx, atlasDy);
            if (alphaMask && baseSample.a < 0.5) discard;
            vec4 packedSurface = textureGrad(characterSurface, atlasUv, atlasDx, atlasDy);
            material.baseColor *= baseSample.rgb;
            material.diffuseColor = material.baseColor;
            material.roughness = clamp(packedSurface.b, 0.045, 1.0);
            material.metalness = clamp(packedSurface.a, 0.0, 1.0);
            material.f0 = mix(material.f0, material.baseColor, material.metalness);
            material.diffuseColor *= 1.0 - material.metalness;

            vec2 tangentXY = packedSurface.rg * 2.0 - 1.0;
            vec3 tangentNormal = normalize(vec3(tangentXY,
                sqrt(max(1.0 - dot(tangentXY, tangentXY), 0.0001))));
            vec3 dpdx = dFdx(ray), dpdy = dFdy(ray);
            vec2 duvdx = dFdx(material_uv.xy), duvdy = dFdy(material_uv.xy);
            float determinant = duvdx.x * duvdy.y - duvdx.y * duvdy.x;
            if (abs(determinant) > 1e-10) {
                vec3 tangent = (dpdx * duvdy.y - dpdy * duvdx.y) / determinant;
                vec3 bitangent = (dpdy * duvdx.x - dpdx * duvdy.x) / determinant;
                tangent = normalize(tangent - n * dot(n, tangent));
                bitangent = normalize(bitangent - n * dot(n, bitangent)
                                      - tangent * dot(tangent, bitangent));
                n = normalize(tangent * tangentNormal.x
                            + bitangent * tangentNormal.y
                            + n * tangentNormal.z);
            }
        } else {
            material.diffuseColor = material.baseColor;
            material.metalness = 0.0;
        }

        // Environment calibration belongs to this scene adapter, not the reusable BRDFs.
        vec3 calibratedKey = hasCycle() ? keyLight()
            : vec3(1.0, 0.980393, 0.932444) * 0.946757;
        CharacterLighting lighting;
        lighting.keyDirection = sun;
        lighting.keyRadiance = calibratedKey;
        lighting.skyRadiance = skyLight() * vec3(0.47, 0.55, 0.64);
        lighting.groundRadiance = skyLight() * vec3(0.16, 0.12, 0.10);
        lighting.keyVisibility = direct;
        CharacterShade shaded = shadeCharacter(material, lighting, n, -direction,
                                                ribbon_side, ray);
        localDirect = sampleLocalLightsWithF0(vec3(local_xz.x, altitude, local_xz.y), n,
                                        -direction, material.diffuseColor, material.roughness,
                                        material.model == CHARACTER_HAIR, 1.0, material.f0);
        color = shaded.diffuse + shaded.specular + localDirect;
        sceneLight.rgb = shaded.indirect + localDirect;
        if (material.model == CHARACTER_SKIN)
            sceneLight.a = shaded.skinSpecularMask;
#ifndef PLUSD_PLANAR
        int mode = int(clock_data.material_view);
        if (mode >= 1 && mode <= 4) {
            if (mode == 1) target = vec4(material.baseColor, 1.0);
            if (mode == 2) target = vec4(n * 0.5 + 0.5, 1.0);
            if (mode == 3) target = vec4(shaded.diffuse, 1.0);
            if (mode == 4) target = vec4(shaded.specular, 1.0);
            target.a = -1.0;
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
#endif
    }
    vec3 probeLight=vec3(0.0);
    if(surface_type!=1.0){
        probeLight=sampleIrradiance(vec3(local_xz.x,altitude,local_xz.y),
                                    normalize(surface_normal),sceneLight.rgb);
        color+=probeLight;
        sceneLight.rgb+=probeLight;
    }
#ifndef PLUSD_PLANAR
    // Isolate the material's explicitly evaluated local-direct term.
    // Analytic emission or fill folded into the indirect channel is not included.
    if(clock_data.material_view==17.0){
        int selected=int(probeData.localShadow[0].w)-1;
        float visibility=1.0;
        if(selected>=0){
            vec3 point=vec3(local_xz.x,altitude,local_xz.y);
            vec3 normal=normalize(surface_normal);
            float proxy=probeVisible(probeData.pointLights[selected].positionRadius.xyz,point+normal*0.045)?1.0:0.0;
            visibility=spotVisibility(selected,point,normal,proxy);
        }
        target=vec4(vec3(visibility),-1.0);
        return;
    }
    if(clock_data.material_view==15.0){
        target=vec4(1.0-exp(-max(localDirect,vec3(0.0))*2.0),-1.0);
        return;
    }
    if(clock_data.material_view==11.0){
        target=vec4(1.0-exp(-9.0*probeLight),-1.0);
        return;
    }
#endif
    if(surface_type==32.0 && refugeStudioDetail() && refugeStudioReady()){
        vec3 q=vec3(local_xz.x,altitude,local_xz.y)-probeData.refugeOriginLamp.xyz;
        float contact=refugeStudioContact(q,normalize(surface_normal));
        vec3 blocked=min(color,sceneLight.rgb)*contact;
        sceneLight.rgb-=blocked;
        color-=blocked;
    }
    // Carve out the player silhouette while the charge is held, before fog.
    if(actorAnchor.w<0. && clock_data.material_view==0. && probeData.refugeRoute[1].z<-3.) {
        bool art=probeData.refugeRoute[1].z<=-5.;
        float load=clamp((art?-5.:-3.)-probeData.refugeRoute[1].z,0.,1.);
        vec3 axis=normalize(surface_normal);
        // Facet-coherent, low-amplitude contour boil, not random screen noise.
        // No vertex, depth, shadow or gameplay change. Only the artistic rim.
        float variation=0.;
        if(art){
            // Only the foremost skinned actor writes this marker. Keep XYZ and
            // the validity test (w >= .5) of motion reprojection intact.
            motion.w = motion.w >= .5 ? 8. : -8.;
            float tick=floor(clock_data.seconds*12.);
            variation=(hash(vec2(floor(axis.x*9.)+7.*floor(axis.z*9.),tick))-.5)*load;
        }
        float shift=.09*variation;
        float edge=1.-smoothstep(.18+shift,.68+shift,abs(dot(axis,direction)));
        float crown=smoothstep(.54,.91,axis.y);
        float left=clamp(dot(axis,vec3(.71,.04,-.68))*.5+.5,0.,1.);
        vec3 rim=mix(vec3(.06,.31,.61),vec3(1.,.124,.024),left);
        vec3 shadow=color*.175+rim*(.24*edge+.16*crown)*(1.+.10*variation);
        float weight=art && (surface_type==4. || surface_type==5. || surface_type==436.) ? load*.39 : load;
        color=mix(color,shadow,weight);
        sceneLight.rgb=mix(sceneLight.rgb,shadow,weight);
    }
    float distance=length(ray);
    float origin=clock_data.eye.y;
#ifdef PLUSD_PLANAR
    // Only shade the leg from the water plane to the reflected surface.
    distance*=clamp((altitude-clock_data.waterLevel)/max(altitude-origin,0.001),0.0,1.0);
    origin=clock_data.waterLevel;
#endif
    float haze=coastalFog(origin,altitude,distance,clock_data.waterLevel,clock_data.lightDir);
    if(isinf(clock_data.waterLevel)&&clock_data.waterLevel>0.0&&probeData.winterWeather.x>0.0)
        haze=winterStormHaze(haze,distance,probeData.winterWeather.x);
    vec3 air=coastalAirlight(skyLight(),keyLight(),dot(direction,sun),sun.y,clock_data.waterLevel);
    if(surface_type==1.0) sceneLight.a*=1.0-haze;
    else if(surface_type==437.0 || (surface_type==17.0 && clock_data.material_view>=18.0 && clock_data.material_view<=20.0))
        sceneLight.rgb*=1.0-haze; // material data is not radiance
    else sceneLight*=1.0-haze;
#ifdef PLUSD_CINE_FILTER
    pathAux.rgb*=1.-haze;
#endif
#ifndef PLUSD_ATLAS_ONLY
    // LVC uses a 64-rank 8x8 Bayer mask. The same quantized integer
    // threshold is sent to both opaque draws; no temporal random seed.
    if (surface_type==438.0 && clock_data.material_view>=1000.0) {
        uint mode=uint(clock_data.material_view);
        bool incoming=mode>=2000u;
        uint q=mode-(incoming?2000u:1000u);
        if(q<=64u) {
            uvec2 p=uvec2(gl_FragCoord.xy)&7u;
            uint rank=0u;
            for(uint bit=0u;bit<3u;bit++){
                rank=(rank<<2u)|(((p.x^p.y)&1u)*2u+(p.y&1u));
                p>>=1u;
            }
            bool useNext=rank<q;
            if(useNext!=incoming)discard;
            motion.w=-2.0; // local history rejection for blended authored pixels
        }
    }
#endif

    target = vec4(mix(color,air,haze),surface_type);
}
