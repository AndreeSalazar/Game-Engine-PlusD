// Skin specular is packed as a scalar in the light buffer. Its wavelength
// balance is shared by all skin pixels under the current daylight.
vec3 skinSpecularColor() {
    vec3 daylightColor = settings.lightDir!=0u
        ? unpackUnorm4x8(settings.keyCloud).rgb*settings.strength
        : vec3(1.0,0.980393,0.932444)*0.946757;
    return daylightColor*vec3(0.04);
}

// Return a diffuse-only correction. A 3D plane test blocks opposite surfaces
// of the body even when both pixels belong to the same material.
const float SKIN_SSS_RADIUS_INNER = 0.004;
const float SKIN_SSS_RADIUS_OUTER = 0.012;

vec3 skinDiffusion(ivec2 pixel, ivec2 size, vec4 center, vec3 diffuse, float scale,
                   vec3 specularColor) {
    vec2 slope = (vec2(pixel)+0.5-0.5*vec2(size))/scale;
    vec3 sum = vec3(0.0);
    vec3 total = vec3(1.0);
    for (int i=0; i<16; ++i) {
        bool outer = i>=8;
        float metres = outer?SKIN_SSS_RADIUS_OUTER:SKIN_SSS_RADIUS_INNER;
        float projected = min(metres*scale/center.w,12.0);
        vec2 direction = ring[i%8];
        if (outer) direction = mat2(0.92388,0.38268,-0.38268,0.92388)*direction;
        ivec2 offset = ivec2(round(direction*projected));
        ivec2 tap = pixel+offset;
        if (all(equal(offset,ivec2(0))) || any(lessThan(tap,ivec2(0)))
            || any(greaterThanEqual(tap,size))) continue;

        vec4 sampleColor = texelFetch(sceneHDR,tap,0);
        if (sampleColor.a!=4.0) continue;
        vec4 surface = texelFetch(geometry,tap,0);
        vec3 delta = vec3(vec2(offset)*surface.w/scale+slope*(surface.w-center.w),
                          surface.w-center.w);
        float normalAgreement = smoothstep(0.56,0.95,dot(surface.xyz,center.xyz));
        float planeGap = max(abs(dot(center.xyz,delta)),abs(dot(surface.xyz,delta)));
        float continuity = 1.0-smoothstep(0.0025,0.0075,planeGap);
        float range = 1.0-smoothstep(metres,2.0*metres,length(delta));
        float weight = normalAgreement*continuity*range*smoothstep(0.6,1.6,projected);
        vec3 profile = outer?vec3(0.25,0.063,0.014):vec3(0.27,0.22,0.15);
        float specular = texelFetch(sceneLight,tap,0).a;
        vec3 diffuseTap = max(sampleColor.rgb-specularColor*specular,vec3(0.0));
        sum += (diffuseTap-diffuse)*profile*weight;
        total += profile*weight;
    }
    return sum/total;
}
