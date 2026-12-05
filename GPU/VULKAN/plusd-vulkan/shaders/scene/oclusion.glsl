// Stable per-pixel rotation decorrelates the AO pattern without temporal noise.
float aoRotation(ivec2 pixel) {
    uint hash = uint(pixel.x) * 0x8da6b343u ^ uint(pixel.y) * 0xd8163841u ^ 0xcb1ab31fu;
    hash ^= hash >> 16;
    hash *= 0x7feb352du;
    hash ^= hash >> 15;
    hash *= 0x846ca68bu;
    hash ^= hash >> 16;
    return float(hash & 0x00ffffffu) * (6.28318530718 / 16777216.0);
}

const vec2 AO_DIRECTIONS[16] = vec2[](
    vec2(1.0, 0.0), vec2(0.923879533, 0.382683432),
    vec2(0.707106781, 0.707106781), vec2(0.382683432, 0.923879533),
    vec2(0.0, 1.0), vec2(-0.382683432, 0.923879533),
    vec2(-0.707106781, 0.707106781), vec2(-0.923879533, 0.382683432),
    vec2(-1.0, 0.0), vec2(-0.923879533, -0.382683432),
    vec2(-0.707106781, -0.707106781), vec2(-0.382683432, -0.923879533),
    vec2(0.0, -1.0), vec2(0.382683432, -0.923879533),
    vec2(0.707106781, -0.707106781), vec2(0.923879533, -0.382683432)
);

// Estimate the obscured hemisphere with two world-space neighbourhoods.
// The 16-sample kernel is rotated per pixel and normalized to the old weight.
// The plane bias suppresses self-occlusion from depth quantisation.
float ambientVisibility(ivec2 pixel, ivec2 size, vec3 position, vec3 normal, float scale) {
    vec2 slope = (vec2(pixel)+0.5-0.5*vec2(size))/scale;
    float rotationAngle = aoRotation(pixel);
    vec2 rotation = vec2(cos(rotationAngle), sin(rotationAngle));
    float obscurance = 0.0;
    for (int band=0; band<2; ++band) {
        float radius = band==0 ? 0.18 : 1.15;
        float projected = radius*scale/position.z;
        float bandFade = smoothstep(1.0,3.0,projected);
        float sum = 0.0;
        for (int i=0; i<16; ++i) {
            float u = (float(i)+0.5)/16.0;
            vec2 baseDirection = AO_DIRECTIONS[(i+band*5)%16];
            vec2 direction = vec2(baseDirection.x*rotation.x-baseDirection.y*rotation.y,
                                  baseDirection.x*rotation.y+baseDirection.y*rotation.x);
            vec2 spiral = direction*sqrt(u);
            ivec2 offset = ivec2(round(spiral*min(projected,96.0)));
            ivec2 samplePixel = pixel+offset;
            if (all(equal(offset,ivec2(0))) || any(lessThan(samplePixel,ivec2(0)))
                || any(greaterThanEqual(samplePixel,size))) continue;

            float depth = texelFetch(geometry,samplePixel,0).w;
            if (depth<=0.0) continue;
            vec3 delta = vec3(vec2(offset)*depth/scale+slope*(depth-position.z),depth-position.z);
            float distanceSquared = dot(delta,delta);
            float falloff = max(1.0-distanceSquared/(radius*radius),0.0);
            float bias = max(0.003,0.018*radius);
            float hemisphere = max(dot(normal,delta)-bias,0.0)
                             * inversesqrt(distanceSquared+bias*bias);
            sum += hemisphere*falloff*falloff;
        }
        sum *= 12.0/16.0;
        obscurance += sum*bandFade*(band==0?0.30:0.23);
    }
    return exp(-obscurance);
}
