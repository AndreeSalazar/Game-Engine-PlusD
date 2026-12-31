// Sample a finite reflection ray in projected pixel space. Reciprocal depth
// varies linearly along the projected segment, including at grazing angles.
float waterReflectionHit(vec3 origin, vec3 direction, float scale, ivec2 size,
                         out ivec2 hit, out vec3 surfacePoint) {
    const float maxDistance = 36.0;
    float lengthMetres = maxDistance;
    if (direction.z < 0.0)
        lengthMetres = min(lengthMetres,(origin.z-0.08)/-direction.z);
    if (lengthMetres < 0.10) return 0.0;

    vec3 end = origin+direction*lengthMetres;
    vec2 center = vec2(size)*0.5;
    vec2 startPixel = center+origin.xy*scale/origin.z;
    vec2 delta = (end.xy/end.z-origin.xy/origin.z)*scale;
    float extent = max(abs(delta.x),abs(delta.y));
    if (extent < 1.0) return 0.0;

    vec2 reciprocal = 1.0/vec2(origin.z,end.z);
    // The fixed budget limits very long projected rays without large strides.
    float stride = clamp(extent/40.0,1.0,4.0);
    float previousT = 0.0;
    for (int i=1; i<=48; ++i) {
        float t = min(float(i)*stride/extent,1.0);
        vec2 rayPixel = startPixel+delta*t;
        if (any(lessThan(rayPixel,vec2(0))) || any(greaterThanEqual(rayPixel,vec2(size)))) break;

        ivec2 samplePixel = ivec2(rayPixel);
        vec4 surface = texelFetch(geometry,samplePixel,0);
        float before = 1.0/mix(reciprocal.x,reciprocal.y,previousT);
        float after = 1.0/mix(reciprocal.x,reciprocal.y,t);
        float thickness = clamp(0.02+0.008*surface.w,0.03,0.25);
        if (surface.w>0.0 && min(before,after)<surface.w+thickness
            && max(before,after)>=surface.w-0.02) {
            float layer = texelFetch(sceneHDR,samplePixel,0).a;
            if (layer>=0.0 && layer!=1.0 && layer!=2.0) {
                vec3 point = vec3((vec2(samplePixel)+0.5-center)/scale,1.0)*surface.w;
                vec3 fromOrigin = point-origin;
                float along = dot(fromOrigin,direction);
                float miss = length(fromOrigin-direction*along);
                float tolerance = max(0.045,1.7*stride*surface.w/scale);
                if (along>0.09 && along<=lengthMetres && miss<tolerance) {
                    float facing = dot(surface.xyz,-direction);
                    // Thin leaves and hair are two-sided.
                    if (layer==6.0 || layer==10.0) facing=abs(facing);
                    float angleWeight = smoothstep(0.02,0.24,facing);
                    float distanceWeight = 1.0-smoothstep(18.0,maxDistance,along);
                    vec2 uv = rayPixel/vec2(size);
                    vec2 border = min(uv,1.0-uv);
                    float edgeWeight = smoothstep(0.0,0.075,min(border.x,border.y));
                    float confidence = angleWeight*distanceWeight*edgeWeight
                                     *(1.0-smoothstep(0.4,1.0,miss/tolerance));
                    if (confidence>0.0) {
                        hit=samplePixel;
                        surfacePoint=point;
                        return confidence;
                    }
                }
            }
        }
        if (t>=1.0) break;
        previousT=t;
    }
    return 0.0;
}

// Filter the planar signal itself instead of replacing distant geometry with sky.
// Near water keeps the original sample; only unresolved waves use extra taps.
vec3 waterPlanarRadiance(vec2 uv, float waveFootprint) {
    vec3 sharp=textureLod(planarColor,clamp(uv,0.0,1.0),0.0).rgb;
    float amount=smoothstep(0.0,1.0,waveFootprint);
    if(amount<=0.0) return sharp;
    vec2 radius=mix(0.75,2.25,amount)/vec2(textureSize(planarColor,0));
    vec3 cross=textureLod(planarColor,clamp(uv+vec2(radius.x,0.0),0.0,1.0),0.0).rgb
              +textureLod(planarColor,clamp(uv-vec2(radius.x,0.0),0.0,1.0),0.0).rgb
              +textureLod(planarColor,clamp(uv+vec2(0.0,radius.y),0.0,1.0),0.0).rgb
              +textureLod(planarColor,clamp(uv-vec2(0.0,radius.y),0.0,1.0),0.0).rgb;
    return mix(sharp,cross*0.25,amount*0.65);
}
