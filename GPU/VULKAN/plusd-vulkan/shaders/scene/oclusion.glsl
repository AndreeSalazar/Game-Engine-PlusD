// Estimate the obscured hemisphere with two world-space neighbourhoods.
// The plane bias suppresses self-occlusion from depth quantisation.
float ambientVisibility(ivec2 pixel, ivec2 size, vec3 position, vec3 normal, float scale) {
    vec2 slope = (vec2(pixel)+0.5-0.5*vec2(size))/scale;
    float obscurance = 0.0;
    for (int band=0; band<2; ++band) {
        float radius = band==0 ? 0.18 : 1.15;
        float projected = radius*scale/position.z;
        float bandFade = smoothstep(1.0,3.0,projected);
        float sum = 0.0;
        for (int i=0; i<12; ++i) {
            float u = (float(i)+0.5)/12.0;
            float angle = (float(i)+0.5*float(band))*2.39996323;
            vec2 spiral = vec2(cos(angle),sin(angle))*sqrt(u);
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
        obscurance += sum*bandFade*(band==0?0.30:0.23);
    }
    return exp(-obscurance);
}
