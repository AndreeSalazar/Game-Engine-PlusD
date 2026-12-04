#version 450
layout(binding=0) uniform sampler2D sceneHDR;
layout(binding=1) uniform sampler2D geometry;
layout(binding=3) uniform sampler2D shadowNear;
layout(binding=4) uniform sampler2D shadowFar;
layout(binding=2) uniform sampler2D historyHDR;
layout(binding=5) uniform sampler2D previousGeometry;
layout(binding=6) uniform sampler2D sceneMotion;
layout(push_constant) uniform OutputSettings {vec4 oldX; vec4 oldY; vec4 oldZ; vec4 oldLens; layout(offset=64) float focal; float historyValid; float sunX; float sunY; float sunZ; float materialView; float rightX; float rightY; float rightZ; layout(offset=108) uint lightDir; layout(offset=124) float exposure;} settings;
layout(location=0) out vec4 result;
const vec2 ring[8]=vec2[](vec2(1,0),vec2(0.707,0.707),vec2(0,1),vec2(-0.707,0.707),vec2(-1,0),vec2(-0.707,-0.707),vec2(0,-1),vec2(0.707,-0.707));
// Compare each stored depth at its texel centre on the receiver's plane.
float filterShadow(sampler2D map, vec2 lightXY, float span, float depth,
                   vec2 depthSlope, float bias) {
    ivec2 size = textureSize(map, 0);
    vec2 pixel = (0.5 + lightXY / span) * vec2(size) - 0.5;
    ivec2 nearest = ivec2(floor(pixel + 0.5));
    float lit = 0.0, weights = 0.0;
    for (int y=-2; y<=2; ++y) for (int x=-2; x<=2; ++x) {
        ivec2 tap = clamp(nearest + ivec2(x,y), ivec2(0), size-1);
        vec2 offset = vec2(tap) - pixel;
        vec2 tent = max(vec2(0.0), 2.0-abs(offset));
        float w = tent.x * tent.y;
        float receiver = depth + dot(depthSlope, offset * span / vec2(size));
        lit += w * step(receiver-bias, texelFetch(map,tap,0).r);
        weights += w;
    }
    return lit / max(weights,0.001);
}
float shadowVisibility(vec3 position,vec3 normal,vec3 sun){
    vec3 right=vec3(settings.rightX,settings.rightY,settings.rightZ);
    vec3 up=cross(sun,right);
    vec2 lightXY=vec2(dot(position,right),-dot(position,up));
    float edge=max(abs(lightXY.x),abs(lightXY.y));
    float depth=(400.0-dot(position,sun))/800.0;
    if(edge>127.5 || depth<0.0 || depth>1.0)return 1.0;
    float ndl=dot(normal,sun);
    vec2 slope=vec2(dot(normal,right),-dot(normal,up))
               / (800.0*(ndl<0.0?-1.0:1.0)*max(abs(ndl),0.05));
    float bias=(0.008+0.0009*length(position))/800.0;
    if(edge<=20.0) return filterShadow(shadowNear,lightXY,48.0,depth,slope,bias);
    float farValue=filterShadow(shadowFar,lightXY,256.0,depth,slope,bias*2.0);
    if(edge>=23.8)return mix(farValue,1.0,smoothstep(122.0,127.5,edge));
    return mix(filterShadow(shadowNear,lightXY,48.0,depth,slope,bias),farValue,smoothstep(20.0,23.8,edge));
}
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
#include "materials/cabello-cobertura.glsl"

vec3 resolveEdges(ivec2 p, ivec2 size, vec4 center, float depth) {
    vec3 taps[4];
    float l[4];
    const ivec2 dirs[4]=ivec2[](ivec2(-1,0),ivec2(1,0),ivec2(0,-1),ivec2(0,1));
    float mid=edgeLuma(center.rgb);
    float coverage=0.0;
    vec3 strandColor=vec3(0.0);
    for(int i=0;i<4;++i){
        ivec2 q=clamp(p+dirs[i],ivec2(0),size-1);
        vec4 neighbor=texelFetch(sceneHDR,q,0);
        taps[i]=neighbor.rgb;
        l[i]=edgeLuma(taps[i]);
        gatherHairEdge(q,center,neighbor,depth,1.0,strandColor,coverage);
    }
    if(coverage>0.0){
        // Diagonals round a detected boundary without extending isolated samples.
        for(int i=0;i<4;++i){
            ivec2 q=p+ivec2((i&1)==0?-1:1,(i&2)==0?-1:1);
            if(any(lessThan(q,ivec2(0))) || any(greaterThanEqual(q,size))) continue;
            gatherHairEdge(q,center,texelFetch(sceneHDR,q,0),depth,0.33,strandColor,coverage);
        }
        return mix(center.rgb,strandColor/coverage,min(coverage,0.42));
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

// Ambient obscurance in camera space, with a metre-scale falloff and
// two sampling radii to retain contact at the neck and around clothing.
float ambientVisibility(ivec2 pixel, ivec2 size, vec3 position, vec3 normal,float scale){
    float occ=0.0;
    float count=0.0;
    for(int i=0;i<24;++i){
        float radius=i<12?0.14:0.95;
        float t=(float(i%12)+0.5)/12.0;
        float angle=float(i)*2.39996323;
        vec2 stepPx=vec2(cos(angle),sin(angle))*sqrt(t)*clamp(radius*scale/position.z,1.0,80.0);
        ivec2 p=pixel+ivec2(round(stepPx));
        if(all(equal(p,pixel))||any(lessThan(p,ivec2(0)))||any(greaterThanEqual(p,size))) continue;
        count+=1.0;
        float z=texelFetch(geometry,p,0).w;
        if(z<=0.0) continue;
        vec3 delta=vec3((vec2(p)+0.5-0.5*vec2(size))*z/scale,z)-position;
        float d2=dot(delta,delta);
        float falloff=max(0.0,1.0-d2/(radius*radius));
        float bias=max(0.0015,0.008*radius);
        occ+=falloff*falloff*max(0.0,dot(normal,delta)-bias)*inversesqrt(max(d2,1e-8));
    }
    return exp(-3.0*occ/max(count,1.0));
}
// Compact HDR bloom for the native preview. Suppress isolated hot samples
// with luminance weighting and gather at two screen-space scales.
vec3 bloomHalo(ivec2 pixel,ivec2 size,float exposure){
    vec3 halo=vec3(0.0);
    float total=0.0;
    for(int i=0;i<16;++i){
        float radius=(i<8?3.0:8.0)*float(size.y)/720.0;
        vec2 axis=ring[i%8];
        if(i>=8) axis=mat2(0.92388,0.38268,-0.38268,0.92388)*axis;
        ivec2 tap=pixel+ivec2(round(axis*radius));
        if(any(lessThan(tap,ivec2(0)))||any(greaterThanEqual(tap,size))) continue;
        vec4 sampleHDR=texelFetch(sceneHDR,tap,0);
        if(sampleHDR.a<0.0) continue;
        vec3 light=max(sampleHDR.rgb*exposure,vec3(0.0));
        float y=dot(light,vec3(0.2126,0.7152,0.0722));
        float w=(i<8?1.0:0.45)/(1.0+y);
        halo+=light*(max(y-0.85,0.0)/max(y,0.001))*w;
        total+=w;
    }
    return halo/max(total,0.001);
}
#include "materials/piel-difusion.glsl"

bool staticSurface(float layer) {
    return layer == 0.0 || layer == 7.0 || layer == 8.0 || layer == 9.0 || layer == 11.0;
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
    vec3 sum = vec3(0.0);
    float weights = 0.0;
    for (int y = 0; y < 2; ++y) for (int x = 0; x < 2; ++x) {
        ivec2 tap = min(first + ivec2(x, y), size - 1);
        vec4 previous = texelFetch(historyHDR, tap, 0);
        vec4 surface = texelFetch(previousGeometry, tap, 0);
        if (previous.a != layer || surface.w <= 0.0 ||
            abs(surface.w - old.z) > tolerance || dot(surface.xyz, oldNormal) < 0.85) continue;
        float weight = (x == 0 ? 1.0 - fraction.x : fraction.x) *
                       (y == 0 ? 1.0 - fraction.y : fraction.y);
        sum += previous.rgb * weight;
        weights += weight;
    }
    return vec4(sum / max(weights, 0.001), weights);
}

vec3 resolveHistory(ivec2 pixel, ivec2 size, vec4 scene, vec4 surface, vec3 position, vec3 resolved) {
    bool animated = scene.a == 10.0 || (scene.a >= 3.0 && scene.a <= 6.0);
    vec4 motion = animated ? texelFetch(sceneMotion, pixel, 0) : vec4(0.0);
    if (animated && motion.w < 0.5) return resolved;
    vec3 displacement = motion.xyz;
    vec4 previous = reprojectOpaque(position + displacement, surface.xyz, scene.a, size);
    if (previous.a < 0.25) return resolved;

    vec3 lower = min(scene.rgb, resolved);
    vec3 upper = max(scene.rgb, resolved);
    const ivec2 neighbours[4] = ivec2[](ivec2(-1, 0), ivec2(1, 0), ivec2(0, -1), ivec2(0, 1));
    for (int i = 0; i < 4; ++i) {
        ivec2 tap = clamp(pixel + neighbours[i], ivec2(0), size - 1);
        vec4 colour = texelFetch(sceneHDR, tap, 0);
        vec4 geometryTap = texelFetch(geometry, tap, 0);
        if (colour.a == scene.a && geometryTap.w > 0.0 &&
            abs(geometryTap.w - surface.w) < max(0.03, 0.004 * surface.w) &&
            dot(geometryTap.xyz, surface.xyz) > 0.85) {
            lower = min(lower, colour.rgb);
            upper = max(upper, colour.rgb);
        }
    }
    vec3 bounded = clamp(previous.rgb, lower - 0.01, upper + 0.01);
    return mix(resolved, bounded, (scene.a == 6.0 ? 0.13 : 0.24) * previous.a);
}

void main(){
 ivec2 pixel=ivec2(gl_FragCoord.xy), size=textureSize(sceneHDR,0);
 if(settings.oldLens.y>=2.0){
     vec3 motion=texelFetch(sceneMotion,pixel,0).xyz;
     float layer=texelFetch(sceneHDR,pixel,0).a;
     if(settings.oldLens.y>=6.0) {
         if(layer!=6.0) motion=vec3(0.0);
     } else if(settings.oldLens.y>=4.0 && !(layer>=3.0 && layer<=6.0)) {
         motion=vec3(0.0);
     }
     result=vec4(clamp(abs(motion)*450.0,0.0,1.0),1.0);
     return;
 }
 vec4 scene=texelFetch(sceneHDR,pixel,0);
 vec3 color=scene.rgb;
 if(scene.a<0.0){result=vec4(color,1);return;}
 vec4 center=texelFetch(geometry,pixel,0);
 float scale=0.5*float(size.y)*settings.focal;
 vec2 slope=(gl_FragCoord.xy-vec2(size)*0.5)/scale;
 vec3 position=vec3(slope,1.0)*center.w;
 ivec2 hit;
 vec3 sun=normalize(vec3(settings.sunX,settings.sunY,settings.sunZ));
 bool effects=(settings.lightDir & 0x04000000u)==0u;
 if(effects) color=resolveEdges(pixel,size,scene,center.w);
 // Dynamic inputs come from the previous wind or skinned pose.
 if(effects && (staticSurface(scene.a) || scene.a==10.0 || (scene.a>=3.0 && scene.a<=6.0)) && center.w>0.0 && settings.historyValid>0.5 && settings.oldLens.y<0.5){
     color=resolveHistory(pixel,size,scene,center,position,color);
 }
 if(effects && center.w>0.0)color*=mix(0.55,1.0,shadowVisibility(position,center.xyz,sun));
 if(effects && center.w>0.0 && scene.a==1.0){
    vec3 reflected=reflect(normalize(position),center.xyz);
    if(traceSurface(position+center.xyz*0.06,reflected,scale,size,0.38,hit)){
        vec4 sampleColor=texelFetch(sceneHDR,hit,0);
        if(sampleColor.a!=1.0 && sampleColor.a!=2.0){
            if(settings.historyValid>0.5 && staticSurface(sampleColor.a)){
                vec4 surface=texelFetch(geometry,hit,0);
                vec3 hitPosition=vec3((vec2(hit)+0.5-vec2(size)*0.5)/scale,1.0)*surface.w;
                vec4 prev=reprojectOpaque(hitPosition,surface.xyz,sampleColor.a,size);
                if(prev.a>=0.25)
                    sampleColor.rgb=mix(sampleColor.rgb,clamp(prev.rgb,sampleColor.rgb-0.06,sampleColor.rgb+0.06),0.25*prev.a);
            }
            float fresnel=0.02+0.98*pow(1.0-clamp(dot(center.xyz,-normalize(position)),0.0,1.0),5.0);
            // Fade traces near the image boundary where reflection data ends.
            vec2 uvHit=(vec2(hit)+0.5)/vec2(size);
            vec2 edge=min(uvHit,1.0-uvHit);
            float confidence=smoothstep(0.0,0.08,min(edge.x,edge.y));
            color=mix(color,sampleColor.rgb,fresnel*confidence);
        }
    }
 }
 // Apply short-range shadows and ambient visibility to opaque surfaces.
 if(effects && center.w>0.0 && scene.a!=1.0){
    if(dot(center.xyz,sun)>0.0 && traceSurface(position+center.xyz*0.045,sun,scale,size,0.09,hit))
        color*=0.76;
    float radius=clamp(0.65*scale/center.w,1.0,32.0);

    vec3 bounce=vec3(0.0);
    for(int i=0;i<8;i++){
       ivec2 p=pixel+ivec2(round(ring[i]*radius*(i%2==0?1.0:0.55)));
       if(any(lessThan(p,ivec2(0)))||any(greaterThanEqual(p,size))) continue;
       float z=texelFetch(geometry,p,0).w;
       if(z<=0.0) continue;
       vec3 delta=vec3(vec2(p-pixel)*z/scale+slope*(z-center.w),z-center.w);
       float dist=length(delta);
       if(dist>0.02 && dist<1.1){
           vec3 toSample=delta/dist;
           float facing=max(dot(center.xyz,toSample),0.0)*max(dot(texelFetch(geometry,p,0).xyz,-toSample),0.0);
           bounce+=min(texelFetch(sceneHDR,p,0).rgb,vec3(2.0))*facing*(1.0-dist/1.1);
       }

    }
    if(scene.a==4.0 && settings.materialView!=5.0) color+=skinDiffusion(pixel,size,center,scene.rgb,scale);
    float visibility=ambientVisibility(pixel,size,position,center.xyz,scale);
    color*=mix(visibility,1.0,0.58*max(dot(center.xyz,sun),0.0));
    color+=0.18*bounce/8.0;
 }
 float exposure=exp2(settings.exposure);
 color=max(color*exposure,vec3(0));
 if(effects) color+=0.12*bloomHalo(pixel,size,exposure);
 if(((settings.lightDir>>24)&3u)==2u){
    float peak=max(max(color.r,color.g),color.b);
    if(peak>0.7){float excess=peak-0.7;color*=(0.7+0.3*excess/(excess+0.3))/peak;}
 }
 result=vec4(color,1);
}
