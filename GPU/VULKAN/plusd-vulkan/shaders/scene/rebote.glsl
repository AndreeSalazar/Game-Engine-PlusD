// Private per-fragment diagnostic state, never atomics or persistent memory.
uint bounceAuditMode=0u;
uint bounceAuditCount=0u;
uint bounceAuditStableGeometry=0u;
uint bounceAuditStableHdr=0u;
uint bounceAuditSource=0u;
bool bounceAuditReceiver=false;

vec3 bounceAuditBytes(uvec3 bytes) {
    vec3 s=vec3(bytes)/255.0;
    return mix(pow((s+0.055)/1.055,vec3(2.4)),s/12.92,lessThanEqual(s,vec3(0.04045)));
}

struct BounceLight {
    vec3 sun;
    vec3 lightRight;
    vec3 worldUp;
    vec3 sky;
    vec3 solar;
    float eyeHeight;
    float sea;
    bool authoredPracticals;
    vec4 shadowCascades[3];
};

// Cheaper sunlight test for a secondary emitter. The receiver keeps the
// filtered shadow test in the main composition.
float emitterShadowTap(sampler2D map, vec2 lightXY, float span, float depth) {
    vec2 uv=0.5+lightXY/span;
    ivec2 size=textureSize(map,0);
    ivec2 pixel=clamp(ivec2(uv*vec2(size)),ivec2(0),size-1);
    // Legacy bias is 0.08/0.028 metres in the 800 m map. Keep those
    // literal normalized values in default mode, scale only the macro pilot.
    float lo=macroShadowDepth()?0.08/macroShadowDepthSpan:0.00010;
    float hi=macroShadowDepth()?0.028/macroShadowDepthSpan:0.000035;
    return smoothstep(depth-lo,depth-hi,texelFetch(map,pixel,0).r);
}

float emitterSun(vec3 point, BounceLight light) {
    vec3 lightUp=cross(light.sun,light.lightRight);
    vec2 xy=vec2(dot(point,light.lightRight),-dot(point,lightUp));
    float depth=0.5-shadowDepthUnits(dot(point,light.sun));
    if(depth<0.0 || depth>1.0) return 1.0;
    vec4 a=light.shadowCascades[0], b=light.shadowCascades[1], c=light.shadowCascades[2];
    vec2 nearXY=xy-a.xy, midXY=xy-b.xy, farXY=xy-c.xy;
    float nearEdge=max(abs(nearXY.x),abs(nearXY.y))/(0.5*a.z);
    float midEdge=max(abs(midXY.x),abs(midXY.y))/(0.5*b.z);
    float farEdge=max(abs(farXY.x),abs(farXY.y))/(0.5*c.z);
    if(nearEdge<=0.82) return emitterShadowTap(shadowNear,nearXY,a.z,depth);
    if(nearEdge<0.98) return mix(emitterShadowTap(shadowNear,nearXY,a.z,depth),emitterShadowTap(shadowMid,midXY,b.z,depth),smoothstep(0.82,0.98,nearEdge));
    if(midEdge<=0.82) return emitterShadowTap(shadowMid,midXY,b.z,depth);
    if(farEdge>=0.99) return 1.0;
    float distant=emitterShadowTap(shadowFar,farXY,c.z,depth);
    if(midEdge<0.98) return mix(emitterShadowTap(shadowMid,midXY,b.z,depth),distant,smoothstep(0.82,0.98,midEdge));
    return mix(distant,1.0,smoothstep(0.94,0.99,farEdge));
}

float screenBounceVisibility(vec3 receiver, vec3 emitter, float scale, ivec2 size) {
    vec3 middle=mix(receiver,emitter,0.5);
    vec2 coordinate=middle.xy*(scale/middle.z)+0.5*vec2(size);
    ivec2 pixel=clamp(ivec2(coordinate),ivec2(0),size-1);
    float depth=texelFetch(geometry,pixel,0).w;
    float margin=max(0.035,0.004*middle.z);
    return depth>0.0 ? 1.0-smoothstep(margin,3.0*margin,middle.z-depth) : 1.0;
}

// The radiance of a source patch is independent of the current receiver.
vec3 sourceRadiance(ivec2 tap, vec4 source, vec3 emitter, BounceLight light) {
    bool water=source.a==1.0;
    bool world=light.shadowCascades[0].w>.5;
    bool exactZero=mod(settings.oldLens.y,16384.0)>=8192.0;
    vec4 layers=pathLight(tap);
    float height=light.eyeHeight+dot(emitter,light.worldUp);
    float fromEye=length(emitter);
    float haze=coastalFog(light.eyeHeight,height,fromEye,light.sea,settings.lightDir);
    vec3 air=coastalAirlight(light.sky,light.solar,dot(emitter/fromEye,light.sun),
                             dot(light.sun,light.worldUp),light.sea)*haze;
    vec3 radiance=max(source.rgb-air,vec3(0.0));
    if(water) radiance=min(max(radiance-layers.rgb*layers.a,vec3(0.0)),vec3(0.18))*0.55;
    else {
        vec3 ambient=min(layers.rgb,radiance);
        vec3 direct=radiance-ambient;
        if(exactZero && all(equal(direct,vec3(0.0)))) radiance=ambient;
        else radiance=ambient+direct*emitterSun(emitter,light);
    }
    if(world){
        if(source.a==437.) radiance*=1.-.75*abs(layers.a);
        float cap=source.a==436.?1.65:.85;
        radiance*=min(1.,cap/max(.001,max(radiance.r,max(radiance.g,radiance.b))));
        return radiance;
    }
    return min(radiance,vec3(0.85));
}

// Estimate one local diffuse bounce. Samples represent geometry patches in
// view space and are accepted only if both faces point toward each other.
vec3 sceneBounce(ivec2 pixel, ivec2 size, vec3 receiver, vec3 normal, float scale,
                 vec3 materialAmbient, float ao, BounceLight light, bool pointCache) {
    bounceAuditReceiver=true;
    vec2 screenCenter=0.5*vec2(size);
    vec3 flux=vec3(0.0);
    bool world=light.shadowCascades[0].w>.5;
    // Experimental bounded adaptive sampling. Conservative absolute error in
    // linear RGB, relative to the existing one-bounce screen estimator.
    float bounceFlags=mod(settings.oldLens.y,32.0);
    bool adaptive=bounceFlags>=8.0;
    bool earlyAdaptive=bounceFlags>=16.0;
    bool exactZero=mod(settings.oldLens.y,16384.0)>=8192.0;
    float discardedBound=0.0;
    const float maxDiscardedBound=0.0015;
    // Ambient RGB is a proxy for the receiving material response.
    vec4 authoredMaterial=texelFetch(sceneMotion,pixel,0);
    bool authored=pathScene(pixel).a==438.0 && authoredMaterial.w<-.5;
    vec3 reflectance=authored?clamp(authoredMaterial.rgb,0.0,1.0):
        clamp(materialAmbient/max(light.sky*0.38,vec3(0.075)),0.0,0.92);
    float receiverScale=max(reflectance.r,max(reflectance.g,reflectance.b))*mix(0.55,1.0,ao)*0.25;
    if(adaptive && receiverScale<=0.0) return vec3(0.0);
    if(exactZero && all(equal(reflectance,vec3(0.0)))) return vec3(0.0);
    // Break up the eight copies of a bright light that a fixed ring creates.
    float phase=6.2831853*fract(52.982*fract(dot(vec2(pixel),vec2(.06711056,.00583715))));
    vec2 rot=vec2(cos(phase),sin(phase));

    for (int band=0; band<2; ++band) {
        float radius=band==0?0.62:3.20;
        float projected=radius*scale/receiver.z;
        float span=min(projected,80.0);
        float support=smoothstep(1.3,3.5,span);
        if (support<=0.0) continue;

        vec3 sum=vec3(0.0);
        for (int i=0; i<8; ++i) {
            vec2 axis=ring[i];
            float fraction=i%2==0?0.78:0.49;
            if (band==1) axis=mat2(0.92388,0.38268,-0.38268,0.92388)*axis;
            if(world) axis=mat2(rot.x,rot.y,-rot.y,rot.x)*axis;
            ivec2 offset=ivec2(round(axis*span*fraction));
            ivec2 tap=pixel+offset;
            if (all(equal(offset,ivec2(0))) || any(lessThan(tap,ivec2(0)))
                || any(greaterThanEqual(tap,size))) continue;

            vec4 surface=texelFetch(geometry,tap,0);
            if (surface.w<=0.0) continue;
            vec3 emitter=vec3((vec2(tap)+0.5-screenCenter)/scale,1.0)*surface.w;
            vec3 between=emitter-receiver;
            float distance=length(between);
            if (distance<0.025 || distance>radius) continue;

            vec3 travel=between/distance;
            float receive=max(dot(normal,travel)-0.025,0.0);
            if (receive<=0.0) continue;
            float reach=1.0-smoothstep(radius*0.42,radius,distance);
            // Mode 2 can reject before fetching source colour/material. By
            // Cauchy–Schwarz, dot(sourceNormal,-travel) <= |sourceNormal|.
            // Use the larger of both possible normals (water and geometry).
            // The 1.001 margin accounts for finite precision of normalized travel.
            if(earlyAdaptive){
                float facingUpper=1.001*max(length(surface.xyz),length(light.worldUp));
                float earlyBound=1.65*receive*facingUpper*reach*support*
                    (band==0?0.48:0.64)*max(receiverScale,0.0);
                if(discardedBound+earlyBound<=maxDiscardedBound){
                    discardedBound+=earlyBound;
                    continue;
                }
            }
            vec4 source=pathScene(tap);
            if (source.a<0.0 || source.a==2.0) continue;
            // Existing emissive screen proxy is replaced on authored receivers
            // when the static CINE transport group is explicitly active.
            if(light.shadowCascades[2].w>.5 && authored && source.a==436.0) continue;
            // A moving body is a poor proxy for a stationary diffuse emitter.
            if (source.a>=3.0 && source.a<=6.0) continue;
            // Authored spill already gives these emissives a world-space
            // footprint. Do not echo their screen silhouette into the wall.
            if(light.authoredPracticals && (source.a==28.0 || source.a==35.0 || source.a==38.0 ||
                                           (source.a>=425.0 && source.a<=430.0 && source.a!=428.0))) continue;
            bool water=source.a==1.0;
            vec3 sourceNormal=water?light.worldUp:surface.xyz;
            float facing=dot(sourceNormal,-travel);
            if (source.a==6.0 || source.a==10.0) facing=abs(facing);
            if (facing<=0.03) continue;

            // The source radiance is clamped below. Both screen visibility and
            // extra occlusion taps have upper bound 1. The same receiver/band
            // scaling is applied after the loop, so the cumulative discarded
            // bound also bounds each output RGB component.
            float radianceCap=world && source.a==436.?1.65:.85;
            float contributionBound=radianceCap*receive*facing*reach*support*
                (band==0?0.48:0.64)*max(receiverScale,0.0);
            if(adaptive && discardedBound+contributionBound<=maxDiscardedBound){
                discardedBound+=contributionBound;
                continue;
            }
            float visibility=screenBounceVisibility(receiver,emitter,scale,size);
            if(world && band==1 && visibility>0.){
                // Reject light leaking through a thin foreground occluder.
                vec3 mid=.5*(receiver+emitter);
                float firstHalf=screenBounceVisibility(receiver,mid,scale,size);
                if(exactZero && firstHalf==0.0) continue;
                visibility*=min(firstHalf,screenBounceVisibility(mid,emitter,scale,size));
            }
            if (visibility<=0.0) continue;
            // Record only taps that reach the source-radiance evaluation.
            if(bounceAuditMode>0u){
                bounceAuditCount++;
                // Same-pixel temporal ceiling, not a reuse certificate: sceneLight,
                // camera bits and shadow epochs are NOT compared in this diagnostic.
                if(bounceAuditMode==18u && settings.historyValid>0.5){
                    if(all(equal(floatBitsToUint(surface),floatBitsToUint(texelFetch(previousGeometry,tap,0))))){
                        bounceAuditStableGeometry++;
                        if(all(equal(floatBitsToUint(source),floatBitsToUint(texelFetch(historyHDR,tap,0)))))
                            bounceAuditStableHdr++;
                    }
                }
                if(bounceAuditMode==uint(band*8+i+1))
                    bounceAuditSource=1u+uint(tap.y)*uint(size.x)+uint(tap.x);
            }
            vec3 radiance;
            if(pointCache){
                vec4 cached=texelFetch(radiancePointCache,tap,0);
                // A tile hint changes work only, never validity. The cache
                // is regenerated THIS frame, and a missing point falls back.
                bool valid=cached.a>0.5;
                if(valid && mod(floor(settings.oldLens.y/1048576.0),2.0)>=1.0){
                    // Binding 12 in the main composition is previous split light;
                    // in preparation it remains the tile hint. The host certifies
                    // the camera, light parameters and unchanged shadow images.
                    valid=all(equal(floatBitsToUint(surface),floatBitsToUint(texelFetch(previousGeometry,tap,0))))
                       && all(equal(floatBitsToUint(source),floatBitsToUint(texelFetch(historyHDR,tap,0))))
                       && all(equal(floatBitsToUint(pathLight(tap)),floatBitsToUint(texelFetch(radianceTileHint,tap,0))));
                }
                radiance=valid?cached.rgb:sourceRadiance(tap,source,emitter,light);
            }else radiance=sourceRadiance(tap,source,emitter,light);
            float weight=visibility*receive*facing*reach;
            sum+=radiance*weight;
        }
        flux+=sum*support*(band==0?0.48:0.64);
    }

    // Receiver reflectance was evaluated before the sampling budget.
    return flux*reflectance*mix(0.55,1.0,ao)*0.25;
}
