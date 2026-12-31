// Default 800 m; optional bounded 4096 m longitudinal pilot. No XY change.
// Keep the legacy arithmetic/literals on the default branch.
const float shadowDepthSpan = 800.0;
const float macroShadowDepthSpan = 4096.0;
bool macroShadowDepth(){return probeData.localShadow[1].w == macroShadowDepthSpan;}
float shadowDepthUnits(float metres){
    return macroShadowDepth()?metres/macroShadowDepthSpan:metres/shadowDepthSpan;
}

// Average blocker separation over the receiver's tangent plane.
float nearShadowRadius(sampler2D map, vec2 pixel, ivec2 nearest, ivec2 size,
                       vec2 texelMetres, float depth, vec2 depthSlope, float bias) {
    float separation = 0.0;
    float weight = 0.0;
    for (int y=-1; y<=1; ++y) for (int x=-1; x<=1; ++x) {
        ivec2 tap = clamp(nearest + 2*ivec2(x,y), ivec2(0), size-1);
        vec2 offset = vec2(tap)-pixel;
        float planeDepth = depth + dot(depthSlope, offset*texelMetres);
        float gap = planeDepth - texelFetch(map,tap,0).r;
        float blocker = step(bias, gap) * max(0.0, 1.0-length(offset)/3.6);
        separation += blocker*gap;
        weight += blocker;
    }
    float metres = (macroShadowDepth()?macroShadowDepthSpan*separation:shadowDepthSpan*separation)/max(weight, 0.001);
    // Approximate the sun's angular radius, then cap the penumbra to the filter footprint.
    return clamp(1.65 + metres*0.0047/texelMetres.x, 1.65, 2.5);
}

// Compare each stored depth at its texel centre on the receiver's plane.
float filterShadow(sampler2D map, vec2 lightXY, float span, float depth,
                   vec2 depthSlope, float bias, bool variableRadius) {
    ivec2 size = textureSize(map, 0);
    vec2 texelMetres = span/vec2(size);
    vec2 pixel = 0.5*vec2(size) + lightXY/texelMetres - 0.5;
    ivec2 nearest = ivec2(floor(pixel + 0.5));
    float radius = variableRadius
        ? nearShadowRadius(map, pixel, nearest, size, texelMetres, depth, depthSlope, bias)
        : 2.0;
    float lit = 0.0, weights = 0.0;
    bool rectangularPcf = mod(settings.oldLens.y,256.0)>=128.0;
    // At fixed radius 2, one of the two extreme offsets per axis has zero weight.
    // All original taps must be interior: clamped duplicates are not discarded.
    if (rectangularPcf && !variableRadius &&
        all(greaterThanEqual(nearest-ivec2(2),ivec2(0))) &&
        all(lessThan(nearest+ivec2(2),size))) {
        ivec2 first = nearest - ivec2(2) + ivec2(greaterThanEqual(pixel,vec2(nearest)));
        for (int y=0; y<4; ++y) for (int x=0; x<4; ++x) {
            ivec2 tap = first + ivec2(x,y);
            vec2 offset = vec2(tap) - pixel;
            vec2 tent = max(vec2(0.0), radius-abs(offset));
            float w = tent.x * tent.y;
            float receiver = depth + dot(depthSlope, offset*texelMetres);
            lit += w * step(receiver-bias, texelFetch(map,tap,0).r);
            weights += w;
        }
        return lit / max(weights,0.001);
    }
    bool exactZeroPcf = mod(settings.oldLens.y,128.0)>=64.0;
    for (int y=-2; y<=2; ++y) for (int x=-2; x<=2; ++x) {
        ivec2 tap = clamp(nearest + ivec2(x,y), ivec2(0), size-1);
        vec2 offset = vec2(tap) - pixel;
        vec2 tent = max(vec2(0.0), radius-abs(offset));
        float w = tent.x * tent.y;
        // Exact zero has no contribution to either nonnegative accumulator.
        if (exactZeroPcf && w == 0.0) continue;
        float receiver = depth + dot(depthSlope, offset*texelMetres);
        lit += w * step(receiver-bias, texelFetch(map,tap,0).r);
        weights += w;
    }
    return lit / max(weights,0.001);
}

// Transition before reaching the edge of a cascade, leaving room for PCF taps.
float shadowVisibility(vec3 position, vec3 normal, vec3 sun, vec3 right, vec4 cascades[3]) {
    vec3 up = cross(sun,right);
    vec2 lightXY = vec2(dot(position,right), -dot(position,up));
    float depth = 0.5 - shadowDepthUnits(dot(position,sun));
    if (depth<0.0 || depth>1.0) return 1.0;
    float ndl = dot(normal,sun);
    vec2 tangentNormal=vec2(dot(normal,right), -dot(normal,up));
    vec2 slope = macroShadowDepth()
        ? tangentNormal/(macroShadowDepthSpan*(ndl<0.0?-1.0:1.0)*max(abs(ndl),0.05))
        : tangentNormal/(shadowDepthSpan*(ndl<0.0?-1.0:1.0)*max(abs(ndl),0.05));
    vec2 nearXY=lightXY-cascades[0].xy;
    vec2 midXY=lightXY-cascades[1].xy;
    vec2 farXY=lightXY-cascades[2].xy;
    float nearEdge=max(abs(nearXY.x),abs(nearXY.y))/(0.5*cascades[0].z);
    float midEdge=max(abs(midXY.x),abs(midXY.y))/(0.5*cascades[1].z);
    float farEdge=max(abs(farXY.x),abs(farXY.y))/(0.5*cascades[2].z);
    float grazing=1.0+sqrt(max(0.0,1.0-ndl*ndl));
    float nearBias=shadowDepthUnits(max(0.008,0.25*grazing*cascades[0].z/float(textureSize(shadowNear,0).x))+0.0006*length(position));
    if(nearEdge<=0.82) return filterShadow(shadowNear,nearXY,cascades[0].z,depth,slope,nearBias,true);
    float midBias=shadowDepthUnits(max(0.008,0.25*grazing*cascades[1].z/float(textureSize(shadowMid,0).x))+0.0006*length(position));
    if(nearEdge<0.98){
        float nearValue=filterShadow(shadowNear,nearXY,cascades[0].z,depth,slope,nearBias,true);
        float midValue=filterShadow(shadowMid,midXY,cascades[1].z,depth,slope,midBias,false);
        return mix(nearValue,midValue,smoothstep(0.82,0.98,nearEdge));
    }
    if(midEdge<=0.82) return filterShadow(shadowMid,midXY,cascades[1].z,depth,slope,midBias,false);
    if(farEdge>=0.99) return 1.0;
    float farBias=shadowDepthUnits(max(0.008,0.25*grazing*cascades[2].z/float(textureSize(shadowFar,0).x))+0.0006*length(position));
    float farValue=filterShadow(shadowFar,farXY,cascades[2].z,depth,slope,farBias,false);
    if(midEdge<0.98){
        float midValue=filterShadow(shadowMid,midXY,cascades[1].z,depth,slope,midBias,false);
        return mix(midValue,farValue,smoothstep(0.82,0.98,midEdge));
    }
    return mix(farValue,1.0,smoothstep(0.94,0.99,farEdge));
}
