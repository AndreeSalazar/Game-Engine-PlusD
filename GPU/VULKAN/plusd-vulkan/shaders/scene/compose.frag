#version 450
layout(binding=0) uniform sampler2D sceneHDR;
layout(binding=1) uniform sampler2D geometry;
layout(binding=3) uniform sampler2D shadowNear;
layout(binding=4) uniform sampler2D shadowFar;
layout(binding=5) uniform sampler2D shadowMid;
layout(binding=2) uniform sampler2D historyHDR;
layout(binding=6) uniform sampler2D previousGeometry;
layout(binding=7) uniform sampler2D sceneMotion;
layout(binding=8) uniform sampler2D sceneLight;
layout(binding=9) uniform sampler2D planarColor;
layout(binding=11) uniform sampler2D radiancePointCache;
layout(binding=12) uniform sampler2D radianceTileHint;
layout(push_constant) uniform OutputSettings {vec4 oldX; vec4 oldY; vec4 oldZ; vec4 oldLens; layout(offset=64) float focal; float historyValid; float sunX; float sunY; float sunZ; float materialView; float rightX; float rightY; float rightZ; float planarEnabled; uint fogUp; layout(offset=108) uint lightDir; uint keyCloud; uint skyAmbient; float strength; float exposure;} settings;
layout(location=0) out vec4 result;
#ifdef PLUSD_CINE_FILTER
vec3 pathDelta(ivec2 p){
    if(settings.materialView!=0.) return vec3(0.);
#ifdef PLUSD_CINE_DELTA
    // Background/non-receivers are cleared to zero by the final producer.
    return texelFetch(radiancePointCache,p,0).rgb;
#else
    vec4 raw=texelFetch(radianceTileHint,p,0);
    if(raw.a<.5) return vec3(0.);
    return texelFetch(radiancePointCache,p,0).rgb-raw.rgb;
#endif
}
vec4 pathScene(ivec2 p){vec4 v=texelFetch(sceneHDR,p,0);
#ifdef PLUSD_CINE_FAST
if(v.a==438.) v.rgb+=pathDelta(p);
#else
v.rgb+=pathDelta(p);
#endif
return v;}
vec4 pathLight(ivec2 p){vec4 v=texelFetch(sceneLight,p,0);v.rgb+=pathDelta(p);return v;}
#else
#define pathScene(p) texelFetch(sceneHDR,p,0)
#define pathLight(p) texelFetch(sceneLight,p,0)
#endif

const vec2 ring[8]=vec2[](vec2(1,0),vec2(0.707,0.707),vec2(0,1),vec2(-0.707,0.707),vec2(-1,0),vec2(-0.707,-0.707),vec2(0,-1),vec2(0.707,-0.707));
#define SCENE_PROBE_BINDING 10
#include "scene-probe-data.glsl"
#include "../shadow/cascades.glsl"
#include "../water/reflejo-pantalla.glsl"
#include "../post/ssr.frag"
#include "../post/curva-filmica.glsl"
#include "../post/night-vision.glsl"

bool traceSurface(vec3 origin,vec3 direction,float scale,ivec2 size,float stepSize,out ivec2 hit) {
    float previousGap=-1.0;
    for(int i=1;i<=18;i++){
        float t=float(i)*stepSize*(1.0+float(i)*0.09);
        vec3 q=origin+direction*t;
        if(q.z<=0.01) break;
        vec2 uv=q.xy*scale/q.z+vec2(size)*0.5;
        if(any(lessThan(uv,vec2(0))) || any(greaterThanEqual(uv,vec2(size)))) break;
        hit=ivec2(uv);
        float z=texelFetch(geometry,hit,0).w;
        float gap=q.z-z;
        if(z>0.0 && previousGap<0.0 && gap>0.01 && gap<max(0.08,0.12*t)) return true;
        previousGap=z>0.0?gap:-1.0;
    }
    return false;
}
// Spatial edge resolve on linear HDR. Measure contrast in compressed luminance
// so single bright specular samples do not smear across the silhouette.
float edgeLuma(vec3 c) {
    float y = dot(c,vec3(0.2126,0.7152,0.0722));
    return y/(1.0+y);
}
#include "materials/cobertura-fina.glsl"

vec3 resolveEdges(ivec2 p, ivec2 size, vec4 center, float depth, out float thinEdge) {
    thinEdge=0.0;
    vec3 taps[4];
    float l[4];
    const ivec2 dirs[4]=ivec2[](ivec2(-1,0),ivec2(1,0),ivec2(0,-1),ivec2(0,1));
    float mid=edgeLuma(center.rgb);
    float coverage=0.0;
    vec3 strandColor=vec3(0.0);
    for(int i=0;i<4;++i){
        ivec2 q=clamp(p+dirs[i],ivec2(0),size-1);
        vec4 neighbor=pathScene(q);
        taps[i]=neighbor.rgb;
        l[i]=edgeLuma(taps[i]);
        gatherThinEdge(q,center,neighbor,depth,1.0,strandColor,coverage);
    }
    if(coverage>0.0){
        // Diagonals round a detected boundary without extending isolated samples.
        for(int i=0;i<4;++i){
            ivec2 q=p+ivec2((i&1)==0?-1:1,(i&2)==0?-1:1);
            if(any(lessThan(q,ivec2(0))) || any(greaterThanEqual(q,size))) continue;
            gatherThinEdge(q,center,pathScene(q),depth,0.38,strandColor,coverage);
        }
        thinEdge=min(coverage,0.48);
        return mix(center.rgb,strandColor/coverage,thinEdge);
    }
    float low=min(mid,min(min(l[0],l[1]),min(l[2],l[3])));
    float high=max(mid,max(max(l[0],l[1]),max(l[2],l[3])));
    float contrast=high-low;
    if(contrast<max(0.025,0.1*high)) return center.rgb;
    vec2 grad=vec2(l[1]-l[0],l[3]-l[2]);
    // Corners and diagonal stair steps benefit most. Straight edges stay sharp.
    float diagonal=min(abs(grad.x),abs(grad.y))/max(0.001,max(abs(grad.x),abs(grad.y)));
    float subpixel=abs(0.25*(l[0]+l[1]+l[2]+l[3])-mid)/contrast;
    float w=clamp(subpixel*(0.22+0.55*diagonal),0.0,0.48);
    return mix(center.rgb,0.25*(taps[0]+taps[1]+taps[2]+taps[3]),w);
}

#include "oclusion.glsl"
#include "niebla.glsl"
#include "rebote.glsl"

#include "bloom-source.glsl"
vec4 bloomCoarse(sampler2D level,ivec2 tap,ivec2 fullSize,int cell){
    // Area-normalized numerator and denominator. Only these two samplers
    // use hardware linear filtering; other composition bindings are unchanged.
    vec2 uv=(vec2(tap)+.5)/(vec2(textureSize(level,0))*float(cell));
    return textureLod(level,uv,0.);
}
// Compact HDR bloom for the native preview. Suppress isolated hot samples
// with luminance weighting and gather at two screen-space scales.
vec3 bloomHalo(ivec2 pixel,ivec2 size,float exposure,bool practicalOnly,bool studio){
    vec3 halo=vec3(0.0);
    float total=0.0;
    bool exactZeroBloom=mod(settings.oldLens.y,8388608.0)>=4194304.0;
    bool pyramid=(settings.lightDir&0x40000000u)!=0u && !practicalOnly && !studio;
    float wideRadius=8.0*float(size.y)/720.0;
    float halfBlend=pyramid?smoothstep(8.,12.,wideRadius):0.;
    float quarterBlend=pyramid?smoothstep(24.,48.,wideRadius):0.;
    // A smaller quarter image at <=2160 lines exists only in bounded QA.
    if(pyramid && wideRadius<=24. && textureSize(radianceTileHint,0).x<textureSize(radiancePointCache,0).x)
        quarterBlend=1.;
    for(int i=0;i<16;++i){
        float radius=(i<8?3.0:8.0)*float(size.y)/720.0;
        vec2 axis=ring[i%8];
        if(i>=8) axis=mat2(0.92388,0.38268,-0.38268,0.92388)*axis;
        ivec2 tap=pixel+ivec2(round(axis*radius));
        if(any(lessThan(tap,ivec2(0)))||any(greaterThanEqual(tap,size))) continue;
        if(i>=8 && halfBlend>0.){
            // Nested four-tap wide ring; full-resolution nucleus is unchanged.
            // Preserve total reference weight, not an exact per-pixel sum.
            vec4 weighted=vec4(0.);
            if(halfBlend<1.) weighted+=(1.-halfBlend)*bloomSource(pathScene(tap),exposure);
            if(i%2==0){
                vec4 coarse=bloomCoarse(radiancePointCache,tap,size,2);
                if(quarterBlend>0.) coarse=mix(coarse,bloomCoarse(radianceTileHint,tap,size,4),quarterBlend);
                weighted+=2.*halfBlend*coarse;
            }
            halo+=weighted.rgb*.45;
            total+=weighted.a*.45;
            continue;
        }
        vec4 sampleHDR=pathScene(tap);
        if(sampleHDR.a<0.0) continue;
        vec3 light=max(sampleHDR.rgb*exposure,vec3(0.0));
        float y=dot(light,vec3(0.2126,0.7152,0.0722));
        float w=(i<8?1.0:0.45)/(1.0+y);
        bool practical=sampleHDR.a==38.0 || sampleHDR.a==28.0 || (sampleHDR.a>=425.0 && sampleHDR.a<=427.0);
        bool tube=sampleHDR.a==429.0;
        bool diode=sampleHDR.a==430.0;
        if(studio && (tube || diode)){
            // Near ring only: protect dark gaps in the diffuser and keep the
            // low-luminance, saturated red diode visible without lowering
            // the threshold for every red surface in the room.
            float signal=diode?light.r:y;
            if(i<8) halo+=light*smoothstep(diode?0.60:0.72,diode?1.22:1.32,signal)*w*(diode?0.30:0.68);
        }else if(!practicalOnly || practical){
            float threshold=practicalOnly?0.75:0.85;
            // Below threshold the numerator is exactly zero for finite HDR.
            // Keep the denominator weight for EVERY original valid tap.
            // !(y<=threshold) preserves the original path for unordered y.
            if(!exactZeroBloom || !(y<=threshold))
                halo+=light*(max(y-threshold,0.0)/max(y,0.001))*w;
        }
        total+=w;
    }
    return halo/max(total,0.001);
}
#include "materials/piel-difusion.glsl"

bool staticSurface(float layer) {
    return layer == 0.0 || layer == 7.0 || layer == 8.0 || layer == 9.0 || layer == 11.0 || layer == 14.0 || layer == 15.0 || layer == 16.0 || layer == 17.0 || layer == 434.0 || layer == 438.0;
}

// Reproject to texel centres. Weight only historical samples of the same surface.
vec4 reprojectOpaque(vec3 position, vec3 normal, float layer, ivec2 size) {
    vec4 point = vec4(position, 1.0);
    vec3 old = vec3(dot(settings.oldX, point), dot(settings.oldY, point), dot(settings.oldZ, point));
    if (old.z <= 0.01) return vec4(0.0);
    vec2 xy = 0.5 * vec2(size) + old.xy / old.z * (0.5 * size.y * settings.oldLens.x);
    if (any(lessThan(xy, vec2(0.5))) || any(greaterThan(xy, vec2(size) - 0.5))) return vec4(0.0);

    vec2 footprint = xy - 0.5;
    ivec2 first = ivec2(floor(footprint));
    vec2 fraction = fract(footprint);
    vec3 oldNormal = vec3(dot(settings.oldX.xyz, normal),
                          dot(settings.oldY.xyz, normal),
                          dot(settings.oldZ.xyz, normal));
    float tolerance = max(0.025, 0.003 * old.z);
    bool foliage = layer==10.0;
    float normalThreshold = thinSurface(layer)?0.72:0.85;
    vec3 sum = vec3(0.0);
    float weights = 0.0;
    for (int y = 0; y < 2; ++y) for (int x = 0; x < 2; ++x) {
        ivec2 tap = min(first + ivec2(x, y), size - 1);
        vec4 previous = texelFetch(historyHDR, tap, 0);
        vec4 surface = texelFetch(previousGeometry, tap, 0);
        float alignment = dot(surface.xyz,oldNormal);
        if (foliage) alignment=abs(alignment);
        if (previous.a != layer || surface.w <= 0.0 ||
            abs(surface.w - old.z) > tolerance || alignment < normalThreshold) continue;
        float weight = (x == 0 ? 1.0 - fraction.x : fraction.x) *
                       (y == 0 ? 1.0 - fraction.y : fraction.y);
        sum += previous.rgb * weight;
        weights += weight;
    }
    return vec4(sum / max(weights, 0.001), weights);
}

vec3 resolveHistory(ivec2 pixel, ivec2 size, vec4 scene, vec4 surface, vec3 position,
                    vec3 resolved, float thinEdge, float scale, out float used) {
    used=0.;
    bool animated = scene.a == 10.0 || (scene.a >= 3.0 && scene.a <= 6.0);
    vec4 motion = animated ? texelFetch(sceneMotion, pixel, 0) : vec4(0.0);
    if (animated && motion.w < 0.5) return resolved;
    if(scene.a==438.0 && texelFetch(sceneMotion,pixel,0).w < -1.5) return resolved;
    vec3 displacement = motion.xyz;
    vec4 previous = reprojectOpaque(position + displacement, surface.xyz, scene.a, size);
    bool thin = thinSurface(scene.a);
    if (previous.a < (thin?0.15:0.25)) return resolved;

    // Rechazo por fantasma: si el color histórico difiere mucho del actual,
    // el píxel probablemente se movió o cambió de material; reducir peso temporal.
    float colorDiff = length(previous.rgb - scene.rgb) / max(length(scene.rgb), 0.001);
    float ghostReject = 1.0 - smoothstep(0.08, 0.35, colorDiff);

    vec3 lower = min(scene.rgb, resolved);
    vec3 upper = max(scene.rgb, resolved);
    const ivec2 neighbours[4] = ivec2[](ivec2(-1, 0), ivec2(1, 0), ivec2(0, -1), ivec2(0, 1));
    for (int i = 0; i < 4; ++i) {
        ivec2 tap = clamp(pixel + neighbours[i], ivec2(0), size - 1);
        vec4 colour = pathScene(tap);
        vec4 geometryTap = texelFetch(geometry, tap, 0);
        if (colour.a == scene.a && geometryTap.w > 0.0 &&
            abs(geometryTap.w - surface.w) < max(0.03, 0.004 * surface.w) &&
            dot(geometryTap.xyz, surface.xyz) > 0.85) {
            lower = min(lower, colour.rgb);
            upper = max(upper, colour.rgb);
        }
    }
    vec3 bounded = clamp(previous.rgb, lower - 0.01, upper + 0.01);
    float temporal = 0.24*previous.a;
    if (thin) {
        float motionPixels = length(displacement)*scale/max(position.z,0.01);
        float deform = 1.0-smoothstep(0.65,4.0,motionPixels);
        float edge = smoothstep(0.04,0.35,thinEdge);
        float continuity = smoothstep(0.15,0.85,previous.a);
        bounded=mix(bounded,resolved,thinEdge);
        temporal = mix(0.24,0.55,edge)*continuity*deform;
    }
    // Aplicar rechazo por fantasma sobre el peso temporal.
    temporal *= ghostReject;
    used=temporal;
    return mix(resolved,bounded,temporal);
}

float winterSkyNoise(vec2 p){
    vec2 cell=floor(p), blend=fract(p);
    blend=blend*blend*(3.0-2.0*blend);
    vec4 h=fract((cell.x+vec4(0,1,0,1))*0.1031+(cell.y+vec4(0,0,1,1))*0.11369);
    h=fract(h*(h+17.17)*(h+31.32));
    return mix(mix(h.x,h.y,blend.x),mix(h.z,h.w,blend.x),blend.y);
}

#include "refuge-room.glsl"
#include "refuge-map.glsl"
#include "ink-impact.glsl"
#include "ink-contour.glsl"
bool hasCycle(){return settings.lightDir!=0u;}
vec3 skyLight(){vec4 s=unpackUnorm4x8(settings.skyAmbient);return hasCycle()?s.rgb*(5.0*s.a):vec3(1.0);}
vec3 keyLight(){return hasCycle()?unpackUnorm4x8(settings.keyCloud).rgb*settings.strength:vec3(1.0);}
vec3 lightDirection(){return hasCycle()?normalize(unpackUnorm4x8(settings.lightDir).xyz*2.0-1.0):normalize(vec3(-0.44,0.29,-0.85));}
#include "weather-field.glsl"
#define noise2 winterSkyNoise
#define CLOUD_CLOCK_SECONDS probeData.winterSkyCamera[0].w
#define CLOUD_KEY_WEATHER settings.keyCloud
#include "atmosfera.glsl"
#undef noise2
#include "refuge-studio.glsl"
#include "refuge-night.glsl"
#include "refuge-studio-air.glsl"
#include "storm-practicals-air.glsl"
#include "spindrift.glsl"
#include "lluvia.glsl"

#include "world-light.glsl"

vec3 winterWorldRay(vec2 slope) {
    return normalize(probeData.winterSkyCamera[1].xyz*slope.x
          -probeData.winterSkyCamera[2].xyz*slope.y+probeData.winterSkyCamera[3].xyz);
}

vec3 winterSky(vec3 ray,vec3 up,vec3 sun,vec3 right){
    float y=dot(ray,up);
    vec3 across=normalize(cross(up,right));
    vec2 samplePos=vec2(dot(ray,right),dot(ray,across))/max(0.32,0.60+y);
    float n=0.68*winterSkyNoise(samplePos*vec2(3.1,5.3)+vec2(3,8))
           +0.32*winterSkyNoise(samplePos*vec2(7.3,11.2)+vec2(1,4));
    float cloud=smoothstep(0.48,0.78,n)*smoothstep(-0.04,0.25,y);
    float sunGlow=pow(max(dot(ray,sun),0.0),9.0)*0.08;
    vec3 blue=mix(vec3(0.52,0.63,0.75),vec3(0.22,0.37,0.56),smoothstep(-0.07,0.75,y));
    return mix(blue,vec3(0.68,0.74,0.80),cloud*0.75)+sunGlow;
}

void main(){
 ivec2 pixel=ivec2(gl_FragCoord.xy), size=textureSize(sceneHDR,0);
 if(settings.materialView>=43.0 && settings.materialView<=46.0){
    vec4 v=texelFetch(radiancePointCache,pixel,0);
    if(settings.materialView==46.0){result=vec4(v.rgb,1.);return;}
    if(settings.materialView==45.0){
       vec3 color=v.a==2.?vec3(.02,.6,.8):v.a==3.?vec3(.03,.8,.15):v.a==4.?vec3(.95,.10,.03):vec3(0.);
       result=vec4(color,1.);return;
    }
    vec3 s=max(v.rgb,vec3(0.))*256.;
    result=vec4(s/(1.+s),1.);return;
 }

 float legacyFlags=mod(settings.oldLens.y,8.0);
 bool exactSun=mod(settings.oldLens.y,64.0)>=32.0;
 // Only the explicit, fenced profile command can select a nonzero family.
 int profileFamily=int(mod(floor(settings.oldLens.y/256.0),8.0));
 bounceAuditMode=uint(mod(floor(settings.oldLens.y/16384.0),32.0));
 bool pointCache=mod(settings.oldLens.y,1048576.0)>=524288.0;
 if(settings.materialView==30.0 || settings.materialView==31.0){
     if(settings.materialView==30.0 && texelFetch(radianceTileHint,pixel/4,0).r<.5){result=vec4(0);return;}
     vec4 surface=texelFetch(geometry,pixel,0);
     vec4 source=pathScene(pixel);
     if(surface.w<=0. || source.a<0. || source.a==2. ||
         (source.a>=3. && source.a<=6.)){result=vec4(0);return;}
     float scale=0.5*float(size.y)*settings.focal;
     vec3 position=vec3((vec2(pixel)+.5-0.5*vec2(size))/scale,1.)*surface.w;
     vec3 sun=normalize(vec3(settings.sunX,settings.sunY,settings.sunZ));
     vec3 right=vec3(settings.rightX,settings.rightY,settings.rightZ);
     vec3 worldUp=fogWorldUp(settings.fogUp);
     vec4 ambient=unpackUnorm4x8(settings.skyAmbient);
     vec3 skyTint=settings.lightDir!=0u?ambient.rgb*(5.0*ambient.a):vec3(1.0);
     vec3 solar=settings.lightDir!=0u?unpackUnorm4x8(settings.keyCloud).rgb*settings.strength:vec3(1.0);
     BounceLight lighting=BounceLight(sun,right,worldUp,skyTint,solar,settings.oldLens.z,settings.oldLens.w,false,probeData.shadowCascade);
     result=vec4(sourceRadiance(pixel,source,position,lighting),1.0);
     return;
 }
 if(legacyFlags>=2.0){
     vec3 motion=pathScene(pixel).a==438.0?vec3(0):texelFetch(sceneMotion,pixel,0).xyz;
     float layer=pathScene(pixel).a;
     if(layer==1.0 || (layer==437.0 && texelFetch(sceneMotion,pixel,0).w < -2.5)) motion=vec3(0.0);
     if(legacyFlags>=6.0) {
         if(layer!=6.0) motion=vec3(0.0);
     } else if(legacyFlags>=4.0 && !(layer>=3.0 && layer<=6.0)) {
         motion=vec3(0.0);
     }
     result=vec4(clamp(abs(motion)*450.0,0.0,1.0),1.0);
     return;
 }
#ifdef PLUSD_CINE_FAST
 vec4 scene=texelFetch(sceneHDR,pixel,0);
 vec3 receiverDelta=scene.a==438.?pathDelta(pixel):vec3(0.);
 scene.rgb+=receiverDelta;
#else
 vec4 scene=pathScene(pixel);
#endif
 if(settings.materialView>=32.0 && settings.materialView<=42.0){
    result=vec4(scene.a<0.0?scene.rgb:vec3(0.),1.);return;
 }
 vec3 color=scene.rgb;
 if(scene.a<0.0){result=vec4(bounceAuditMode>0u?vec3(0.0):color,1);return;}
 vec4 center=texelFetch(geometry,pixel,0);
 float scale=0.5*float(size.y)*settings.focal;
 vec2 slope=(gl_FragCoord.xy-vec2(size)*0.5)/scale;
 vec3 position=vec3(slope,1.0)*center.w;
 ivec2 hit;
 vec3 sun=normalize(vec3(settings.sunX,settings.sunY,settings.sunZ));
 vec3 worldUp=fogWorldUp(settings.fogUp);
 float eyeHeight=settings.oldLens.z;
 float sea=settings.oldLens.w;
 float winterStorm=isinf(sea)&&sea>0.0?max(0.0,-settings.planarEnabled):0.0;
 if(isinf(sea)&&sea>0.0&&center.w==0.0){
    vec3 skyRadiance=winterSky(normalize(vec3(slope,1)),worldUp,sun,
        vec3(settings.rightX,settings.rightY,settings.rightZ));
    if(winterCloudFront()){
        vec3 origin=probeData.winterSkyCamera[0].xyz;
        vec3 ray=winterWorldRay(slope);
        // The low storm deck is the same volume that shadows the terrain. The
        // composition pass provides background for sky pixels without geometry.
        skyRadiance=hazeSky(sky(origin,ray,12),ray,origin.y,sea,settings.lightDir,
                    skyLight(),keyLight(),lightDirection());
    }
    if(winterNightCycle()){
        skyRadiance=winterNightSky(skyRadiance,winterWorldRay(slope));
        scene.rgb=color=mix(skyRadiance,skyLight()*vec3(0.40,0.53,0.71),winterStorm*0.32);
    }else scene.rgb=color=mix(skyRadiance,vec3(0.46,0.55,0.64),winterStorm*(winterCloudFront()?0.34:0.77));
 }
 vec3 direction=position/max(length(position),0.001);
 float altitude=eyeHeight+dot(position,worldUp);
 float haze=coastalFog(eyeHeight,altitude,length(position),sea,settings.lightDir);
 if(winterStorm>0.0) haze=winterStormHaze(haze,length(position),winterStorm);
 if(settings.materialView==8.0){
    result=vec4(vec3(1.0-haze),1.0);
    return;
 }
 // Isolate the directional shadow map from lighting, bloom, SSR, AO and history.
 // Linear scene attachment before the composition effects (fixed exposure).
 if(settings.materialView==16.0){
    result=vec4(max(scene.rgb*exp2(settings.exposure),vec3(0.0)),1.0);
    return;
 }
 if(settings.materialView==13.0){
    vec3 lightRight=vec3(settings.rightX,settings.rightY,settings.rightZ);
    float visibility=center.w>0.0?shadowVisibility(position,center.xyz,sun,lightRight,probeData.shadowCascade):1.0;
    result=vec4(vec3(visibility),1.0);
    return;
 }
 bool effects=(settings.lightDir & 0x04000000u)==0u;
 bool opaque=center.w>0.0 && scene.a!=1.0;
 bool world=probeData.shadowCascade[0].w>.5;
 vec3 keyRight=vec3(settings.rightX,settings.rightY,settings.rightZ);
 if(settings.materialView==25.){
    result=vec4(opaque?cascadeBands(position,sun,keyRight):vec3(0.),1.);return;
 }
 float film=world && scene.a==437.?pathLight(pixel).a:0.;
 // Preserve signed coverage for history and the ray-hit diagnostic. Give SSR
 // only the unused fraction; a miss retains the original full SSR route.
 float ssrFilm=film;
 float ssrResidual=1.;
 if(film<0.){
    vec4 coverage=texelFetch(sceneMotion,pixel,0);
    if(coverage.w < -2.5){
        ssrFilm=-film;
        ssrResidual=1.-clamp(coverage.z,0.,1.);
    }
 }
 if(settings.materialView==29.){
    result=vec4(film<0.?vec3(.05,-film,.8):vec3(0.),1.);return;
 }
 float room=0.0;
 if(opaque && isinf(sea) && sea>0.0){
    vec3 world=probeData.winterSkyCamera[0].xyz+winterWorldRay(slope)*length(position);
    room=refugeInterior(world);
 }
 // Apply the same rule to every receiver in both Nieves sectors, not just the facade.
 bool worldPracticals=nievesPracticals() && isinf(sea) && sea>0.0;
 bool bounceView=settings.materialView==9.0;
 if(bounceView && !opaque){
    result=vec4(0.0,0.0,0.0,1.0);
    return;
 }
 bool water=center.w>0.0 && scene.a==1.0;
 vec4 waterLight=vec4(0.0);
 ivec2 reflectionPixel=ivec2(0);
 vec3 reflectionPoint=vec3(0.0);
 float reflectionConfidence=0.0;
 float waterReflectionSharpness=1.0;
 float waterWaveFootprint=0.0;
 if(water && (effects || settings.materialView==7.0)){
    waterLight=pathLight(pixel);
    waterWaveFootprint=clamp(texelFetch(sceneMotion,pixel,0).z,0.0,1.0);
    waterReflectionSharpness=1.0-0.80*waterWaveFootprint;
    vec3 reflectionRay=reflect(direction,center.xyz);
    reflectionConfidence=waterReflectionHit(position+center.xyz*0.04,reflectionRay,scale,size,
                                            reflectionPixel,reflectionPoint);
            }
    // The old generic SSR was discarded by resolveEdges and used constants.
    // Explicit diagnostics first; default color and water stay unchanged.
    bool ssrInspect=settings.materialView>=18.0 && settings.materialView<=20.0;
    float packedMaterial=ssrInspect && opaque && scene.a==17.0?pathLight(pixel).a:0.0;
    vec2 reflectMaterial=packedMaterial>0.0?ssrMaterial(packedMaterial):vec2(1.0,0.0);
    if(settings.materialView==18.0){
        result=vec4(packedMaterial>0.0?vec3(reflectMaterial.y,reflectMaterial.x,ssrEligibility(reflectMaterial)):vec3(0.0),1.0);
        return;
    }
    float propConfidence=0.0;
    ivec2 propHit=ivec2(0);
    vec3 propPoint=vec3(0.0);
    if(ssrInspect && packedMaterial>0.0)
        propConfidence=ssrHit(position,center.xyz,reflectMaterial,scale,size,propHit,propPoint);
    if(settings.materialView==19.0){
        result=vec4(vec3(propConfidence),1.0);
        return;
    }
    if(settings.materialView==7.0){
    result=vec4(vec3(reflectionConfidence),1.0);
    return;
 }
 if(settings.materialView==6.0){
    float visibility=opaque?materialAmbientVisibility(pixel,size,position,center.xyz,scale,scene.a,room,worldPracticals):1.0;
    result=vec4(vec3(visibility),1.0);
    return;
 }
 float sunVisibility=1.0;
 float thinEdge=0.0;
 if(effects && profileFamily!=4) color=resolveEdges(pixel,size,scene,center.w,thinEdge);
 // Dynamic inputs come from the previous wind or skinned pose.
 bool historySurface=staticSurface(scene.a) || scene.a==10.0 || (scene.a>=3.0 && scene.a<=6.0) || film<0.;
 // Wet reflection history is independent of generic static-surface TAA.
 float used=0.;
 bool historyEnabled=legacyFlags<0.5 || thinSurface(scene.a) || film<0.;
 if(effects && profileFamily!=4 && historyEnabled && historySurface && center.w>0.0 && settings.historyValid>0.5){
     color=resolveHistory(pixel,size,scene,center,position,color,thinEdge,scale,used);
 }
 if(effects && profileFamily!=3 && center.w>0.0 && (!exactSun || water)){
    vec3 lightRight=vec3(settings.rightX,settings.rightY,settings.rightZ);
    sunVisibility=shadowVisibility(position,center.xyz,sun,lightRight,probeData.shadowCascade);
    if(water){
       vec3 skyReflection=waterLight.rgb*waterLight.a;
       vec4 ambient=unpackUnorm4x8(settings.skyAmbient);
       vec3 skyTint=settings.lightDir!=0u?ambient.rgb*(5.0*ambient.a):vec3(1.0);
       vec3 solar=settings.lightDir!=0u?unpackUnorm4x8(settings.keyCloud).rgb*settings.strength:vec3(1.0);
       vec3 airlight=coastalAirlight(skyTint,solar,dot(direction,sun),dot(worldUp,sun),sea)*haze;
       color-=max(color-skyReflection-airlight,vec3(0.0))*0.45*(1.0-sunVisibility);
    }
 }
 vec3 reflectionEnvironment=waterLight.rgb;
 if(water && effects && settings.planarEnabled>0.5){
    vec2 ripples=texelFetch(sceneMotion,pixel,0).xy;
    vec2 uv=gl_FragCoord.xy/vec2(size)+ripples*min(0.12,0.03+center.w*0.004);
    vec2 border=min(uv,1.0-uv);
    float weight=smoothstep(0.0,0.06,min(border.x,border.y));
    vec3 reflected=waterPlanarRadiance(uv,waterWaveFootprint);
    float planarPresence=mix(1.0,0.85,waterWaveFootprint);
    reflectionEnvironment=mix(reflectionEnvironment,reflected,weight*planarPresence);
 }
 if(effects && reflectionConfidence>0.0){
    vec4 sampleColor=pathScene(reflectionPixel);
    vec4 surface=texelFetch(geometry,reflectionPixel,0);
    if(settings.historyValid>0.5 && staticSurface(sampleColor.a)){
        vec4 prev=reprojectOpaque(reflectionPoint,surface.xyz,sampleColor.a,size);
        if(prev.a>=0.25)
            sampleColor.rgb=mix(sampleColor.rgb,clamp(prev.rgb,sampleColor.rgb-0.06,sampleColor.rgb+0.06),0.25*prev.a);
    }
    vec3 lightRight=vec3(settings.rightX,settings.rightY,settings.rightZ);
    float visible=shadowVisibility(reflectionPoint,surface.xyz,sun,lightRight,probeData.shadowCascade);
    vec3 ambient=pathLight(reflectionPixel).rgb;
    sampleColor.rgb-=max(sampleColor.rgb-ambient,vec3(0.0))*(1.0-visible);
    reflectionEnvironment=mix(reflectionEnvironment,sampleColor.rgb,reflectionConfidence*waterReflectionSharpness);
 }
 // Replace only reflected radiance, preserving transmission, glints and foam.
 if(water && effects) color+=(reflectionEnvironment-waterLight.rgb)*waterLight.a;
 // Apply short-range shadows and ambient visibility to opaque surfaces.
 if((effects || bounceView) && opaque){
    if(profileFamily!=3 && !exactSun && dot(center.xyz,sun)>0.0 && traceSurface(position+center.xyz*0.045,sun,scale,size,0.09,hit))
        sunVisibility*=0.76;
#ifdef PLUSD_CINE_FAST
    vec4 light=texelFetch(sceneLight,pixel,0);
    light.rgb+=receiverDelta;
#else
    vec4 light=pathLight(pixel);
#endif
    vec4 ambient=unpackUnorm4x8(settings.skyAmbient);
    vec3 skyTint=settings.lightDir!=0u?ambient.rgb*(5.0*ambient.a):vec3(1.0);
    vec3 solar=settings.lightDir!=0u?unpackUnorm4x8(settings.keyCloud).rgb*settings.strength:vec3(1.0);
    vec3 airlight=min(color,coastalAirlight(skyTint,solar,dot(direction,sun),dot(worldUp,sun),sea)*haze);
    vec3 indirect=min(light.rgb,color-airlight);
    vec3 direct=max(color-airlight-indirect,vec3(0.0));
    // An opaque receiver only consumes sunVisibility in its direct lobe and
    // skin diffusion. If both consumers are absent, even a full PCF/trace
    // cannot alter composition. Water, reflected emitters and diagnostic
    // shadow view still use their original paths. No tolerance/threshold.
    if(profileFamily!=3 && exactSun && (any(notEqual(direct,vec3(0.0))) || (scene.a==4.0 && settings.materialView!=5.0))){
        if(effects) sunVisibility=shadowVisibility(position,center.xyz,sun,keyRight,probeData.shadowCascade);
        if(sunVisibility!=0.0 && dot(center.xyz,sun)>0.0 &&
           traceSurface(position+center.xyz*0.045,sun,scale,size,0.09,hit)) sunVisibility*=0.76;
    }
    float visibility=(profileFamily==1 || settings.materialView==14.0)?1.0:
        materialAmbientVisibility(pixel,size,position,center.xyz,scale,scene.a,room,worldPracticals);
    color=airlight+indirect*visibility+direct*sunVisibility;
    if(scene.a==4.0 && settings.materialView!=5.0){
        vec3 specularColor=skinSpecularColor();
        vec3 diffuse=max(scene.rgb-specularColor*light.a,vec3(0.0));
        vec3 diffusion=skinDiffusion(pixel,size,center,diffuse,scale,specularColor);
        color+=diffusion*mix(visibility,sunVisibility,0.55);
    }
    if(profileFamily!=2 && settings.materialView!=10.0 && (bounceView || (!worldPracticals && room<0.999))){
        vec3 lightRight=vec3(settings.rightX,settings.rightY,settings.rightZ);
        BounceLight lighting=BounceLight(sun,lightRight,worldUp,skyTint,solar,eyeHeight,sea,worldPracticals,probeData.shadowCascade);
        vec3 bounce=sceneBounce(pixel,size,position,center.xyz,scale,light.rgb,visibility,lighting,pointCache);
        if(bounceView){
            result=vec4(1.0-exp(-bounce*30.0),1.0);
            return;
        }
        // The diagnostic remains available; normal Nieves lighting uses
        // world-space fixtures and sky fill rather than recycling screen patches.
        color+=bounce*(1.0-room);
    }
 }
 if(bounceAuditMode>0u){
    bool eligible=center.w>0.0 && scene.a>=0.0 && scene.a!=2.0 &&
        !(scene.a>=3.0 && scene.a<=6.0);
    uvec3 bytes=bounceAuditMode==18u?
        15u*uvec3(bounceAuditCount,bounceAuditStableGeometry,bounceAuditStableHdr):
        bounceAuditMode==17u?
        uvec3(bounceAuditCount*15u,eligible?255u:0u,bounceAuditReceiver?255u:0u):
        uvec3(bounceAuditSource&255u,(bounceAuditSource>>8u)&255u,(bounceAuditSource>>16u)&255u);
    result=vec4(bounceAuditBytes(bytes),1.0);
    return;
 }
 // Add only a bounded, confidence-weighted reflection after edge/history
 // and direct/indirect lighting. No hit means no change. This experiment
 // does not yet replace a physically matched IBL specular term.
 if(settings.materialView==20.0 && propConfidence>0.0){
    vec3 reflected=pathScene(propHit).rgb;
    vec3 ambient=pathLight(propHit).rgb;
    vec3 normal=texelFetch(geometry,propHit,0).xyz;
    vec3 lightRight=vec3(settings.rightX,settings.rightY,settings.rightZ);
    float visible=shadowVisibility(propPoint,normal,sun,lightRight,probeData.shadowCascade);
    reflected-=max(reflected-ambient,vec3(0.0))*(1.0-visible);
    float fresnel=mix(0.04,0.75,reflectMaterial.y);
    fresnel+=(1.0-fresnel)*pow(1.0-clamp(dot(center.xyz,-direction),0.0,1.0),5.0);
    color+=max(reflected,vec3(0.0))*propConfidence*ssrEligibility(reflectMaterial)*fresnel*0.65;
 }
 if(winterNightCycle()){
    float rayEnd=center.w>0.0?length(position):128.0;
    color=winterNightDepth(color,probeData.winterSkyCamera[0].xyz,winterWorldRay(slope),rayEnd,room);
 }
 if(isinf(sea)&&sea>0.0&&probeData.winterGroundParams.x>0.018){
    vec3 worldRay=winterWorldRay(slope);
    float rayEnd=center.w>0.0?length(position):32.0;
    color=compositeDriftingSnow(color,probeData.winterSkyCamera[0].xyz,worldRay,rayEnd);
    color=compositeDoorDraft(color,probeData.winterSkyCamera[0].xyz,worldRay,rayEnd);
 }
 if(opaque && room>0.01){
    color=refugeStudioAir(color,probeData.winterSkyCamera[0].xyz,winterWorldRay(slope),length(position));
 }
 if(winterNightCycle() && room<0.96 && nievesStormArt()>0.001){
    color=stormPorchAir(color,probeData.winterSkyCamera[0].xyz,winterWorldRay(slope),
                       center.w>0.0?length(position):128.0);
 }
 float rainRate=clamp(float((settings.lightDir>>27)&7u)/5.0,0.0,1.0);
 if(settings.materialView==27. || settings.materialView==28. || settings.materialView==47. || settings.materialView==48. || (effects && ssrFilm>.12 && ssrResidual>0.)){
    float atlasFaceHit;
    bool atlasDiagnostic=settings.materialView==47. || settings.materialView==48.;
    bool atlasPilot=settings.materialView==0. && mod(settings.oldLens.y,4194304.0)>=2097152.0;
    vec4 ssr=wetScreen(position,center.xyz,scale,size,sun,keyRight,ssrFilm,atlasDiagnostic||atlasPilot,atlasFaceHit);
    ssr*=ssrResidual;
    atlasFaceHit*=ssrResidual;
    if(settings.materialView==48.){result=vec4(vec3(atlasFaceHit),1.);return;}
    if(settings.materialView==27. || settings.materialView==47.){
        result=vec4(1.-exp(-ssr.rgb*5.),1.);return;
    }
    if(settings.materialView==28.){
        result=vec4(film<0.?vec3(0.,used*4.,0.):vec3(0.,0.,ssr.a*2.),1.);return;
    }
    color+=ssr.rgb;
 }
 if((world && effects && settings.materialView==0.) || settings.materialView==26.){
    vec4 air=worldAir(normalize(vec3(slope,1)),winterWorldRay(slope),
        center.w>0.?length(position):72.,sun,keyRight,rainRate);
    if(settings.materialView==26.){result=vec4(1.-exp(-air.rgb*6.),1.);return;}
    color=color*air.a+air.rgb;
 }
 if(effects && settings.materialView==0.0 && rainRate>0.0 && !(isinf(sea)&&sea>0.0)){
    float rayEnd=center.w>0.0?length(position):110.0;
    color=composeRain(color,probeData.winterSkyCamera[0],winterWorldRay(slope),
                      rayEnd,scale,rainRate);
 }
 bool refugeDisplay=probeData.winterSkyCamera[2].w>0.5;
 float exposure=exp2(settings.exposure-(refugeDisplay?0.08:0.0));
 color=max(color*exposure,vec3(0));
 if(effects && profileFamily!=5 && probeData.serviceLights[0].y<0.5) color+=(refugeDisplay?0.076:0.12)*bloomHalo(pixel,size,exposure,refugeDisplay,
                          refugeDisplay && refugeStudioDetail() && refugeStudioReady());
 // The luminance shoulder protects white snow from clipping without clipping
 // RGB channels independently. Keep warm practicals warm and cool only near-neutrals.
 if(refugeDisplay){
    float y=dot(color,vec3(0.2126,0.7152,0.0722));
    float peak=max(color.r,max(color.g,color.b)), base=min(color.r,min(color.g,color.b));
    float cool=(1.0-smoothstep(0.10,0.55,(peak-base)/max(peak,0.001)))
              *(1.0-smoothstep(0.28,0.72,y));
    color*=mix(vec3(1),vec3(0.965,0.994,1.034),cool);
    float shoulder=0.60+0.40*(1.0-exp(-max(0.0,y-0.60)/0.40));
    color*=min(y,shoulder)/max(y,0.00001);
    float maxCh=max(color.r,max(color.g,color.b));
    if(maxCh>0.98){
        float k=0.98+0.02*(1.0-exp(-(maxCh-0.98)/0.02));
        color*=k/maxCh;
    }
 }else if(((settings.lightDir>>24)&3u)==2u) color=filmicAces(color);
 float nightVision=fract(settings.oldLens.y)*4.0;
 if(settings.materialView==0.0 && nightVision>0.0) color=neuronalNightVision(color,nightVision);
 if(settings.materialView==0. && probeData.refugeRoute[1].z<=-3. && nightVision<=0.){
     vec2 p=gl_FragCoord.xy/vec2(size)-vec2(.49,.47);
     float dim=smoothstep(.11,.65,length(p));
     float heat=smoothstep(.025,.27,color.r-max(color.g,color.b*.85));
     vec3 shade=color*vec3(.24,.39,.48)*(1.-dim*.65);
     vec3 hot=color*vec3(1.37,1.03,.87)+vec3(.16,.009,.002);
     float chargeBase=probeData.refugeRoute[1].z<=-5.?-5.:-3.;
     float tension=clamp(chargeBase-probeData.refugeRoute[1].z,0.,1.);
     color=mix(color,mix(shade,hot,heat),tension);
     if(chargeBase == -5. && tension>0.01)
         color=inkContour(color,pixel,size,center.w,tension);
 }else if(settings.materialView==0. && probeData.refugeRoute[1].z<=-1. && probeData.refugeRoute[1].z>=-2.)
     color=inkImpact(color,gl_FragCoord.xy,vec2(size),-1.-probeData.refugeRoute[1].z);
 if(probeData.refugeRoute[1].z>0.5)
     color=composeRefugeMap(color,gl_FragCoord.xy,vec2(size));
 // Optional generic meter, drawn in final display space after scene effects.
 if(settings.materialView==0. && probeData.refugeRoute[1].w>=1.){
    vec2 screen=gl_FragCoord.xy/vec2(size);
    vec2 q=(screen-vec2(.055,.887))/vec2(.27,.023);
    if(all(greaterThanEqual(q,vec2(-.025,-.18)))&&all(lessThanEqual(q,vec2(1.025,1.18)))){
        vec3 border=vec3(.07,.42,.51);vec3 background=vec3(.015,.025,.035);
        if(q.x<0.||q.x>1.||q.y<0.||q.y>1.) color=border;
        else{
            float f=clamp(probeData.refugeRoute[1].w-1.,0.,1.);
            float seg=fract(q.x*10.);
            vec3 tint=mix(vec3(.16,.75,.93),vec3(1.,.19,.62),smoothstep(.4,1.,f));
            color=(q.x<=f&&seg<.88)?tint:background;
        }
    }
 }
 result=vec4(color,1);
}
