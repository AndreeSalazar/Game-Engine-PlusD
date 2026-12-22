// The orthographic cascades share an 800 m light-space depth interval.
const float shadowDepthSpan = 800.0;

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
    float metres = shadowDepthSpan*separation/max(weight, 0.001);
    // Approximate the sun's angular radius, then cap the penumbra to the filter footprint.
    return clamp(1.35 + metres*0.0047/texelMetres.x, 1.35, 2.5);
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
    for (int y=-2; y<=2; ++y) for (int x=-2; x<=2; ++x) {
        ivec2 tap = clamp(nearest + ivec2(x,y), ivec2(0), size-1);
        vec2 offset = vec2(tap) - pixel;
        vec2 tent = max(vec2(0.0), radius-abs(offset));
        float w = tent.x * tent.y;
        float receiver = depth + dot(depthSlope, offset*texelMetres);
        lit += w * step(receiver-bias, texelFetch(map,tap,0).r);
        weights += w;
    }
    return lit / max(weights,0.001);
}

float shadowVisibility(vec3 position, vec3 normal, vec3 sun, vec3 right) {
    vec3 up = cross(sun,right);
    vec2 lightXY = vec2(dot(position,right), -dot(position,up));
    float edge = max(abs(lightXY.x),abs(lightXY.y));
    float depth = 0.5 - dot(position,sun)/shadowDepthSpan;
    if (edge>127.5 || depth<0.0 || depth>1.0) return 1.0;

    float ndl = dot(normal,sun);
    vec2 slope = vec2(dot(normal,right), -dot(normal,up))
               / (shadowDepthSpan*(ndl<0.0?-1.0:1.0)*max(abs(ndl),0.05));
    float bias = (0.008+0.0009*length(position))/shadowDepthSpan;
    if (edge<=24.0) return filterShadow(shadowNear,lightXY,48.0,depth,slope,bias,true);
    float farValue = filterShadow(shadowFar,lightXY,256.0,depth,slope,bias*2.0,false);
    if (edge>=64.0) return mix(farValue,1.0,smoothstep(122.0,127.5,edge));
    float midValue = filterShadow(shadowMid,lightXY,128.0,depth,slope,bias*1.5,false);
    return mix(midValue,farValue,smoothstep(24.0,64.0,edge));
}
