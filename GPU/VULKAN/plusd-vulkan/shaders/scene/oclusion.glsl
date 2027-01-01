// Immutable spiral axes and radial weights for the exact original band/index.
 // Rounded to binary32; GPU trig approximation and round boundaries require A/B.
const vec3 aoSpiralTable[24] = vec3[24](
    vec3(1.0,0.0,0.2041241527),
    vec3(-0.7373688221,0.6754903793,0.3535533845),
    vec3(0.08742554486,-0.9961710572,0.4564354718),
    vec3(0.6084392667,0.79360044,0.5400617123),
    vec3(-0.9847135544,-0.1741815954,0.612372458),
    vec3(0.8437551856,-0.5367282033,0.6770032048),
    vec3(-0.2596033216,0.9657153487,0.7359800935),
    vec3(-0.4609077871,-0.8874480128,0.7905694246),
    vec3(0.9393215179,0.3430379629,0.8416253924),
    vec3(-0.9243453145,0.3815569282,0.8897565603),
    vec3(0.423845619,-0.9057344198,0.9354143739),
    vec3(0.2992841303,0.9541640282,0.9789450169),
    vec3(0.3623749316,0.9320324063,0.2041241527),
    vec3(-0.8967829347,-0.4424707592,0.3535533845),
    vec3(0.9601445794,-0.2795038521,0.4564354718),
    vec3(-0.5191782713,0.854665935,0.5400617123),
    vec3(-0.1944924891,-0.9809039831,0.612372458),
    vec3(0.8060037494,0.5919104218,0.6770032048),
    vec3(-0.9941517711,0.1079921946,0.7359800935),
    vec3(0.6601089835,-0.7511698604,0.7905694246),
    vec3(0.02066396363,0.9997864962,0.8416253924),
    vec3(-0.690582931,-0.7232532501,0.8897565603),
    vec3(0.9977648854,0.06682251394,0.9354143739),
    vec3(-0.7808588147,0.62470752,0.9789450169)
);

// Estimate the obscured hemisphere with two world-space neighbourhoods.
// The plane bias suppresses self-occlusion from depth quantisation.
float ambientVisibility(ivec2 pixel, ivec2 size, vec3 position, vec3 normal, float scale, float room,
                        bool worldPracticals, bool critical) {
    vec2 slope = (vec2(pixel)+0.5-0.5*vec2(size))/scale;
    float obscurance = 0.0;
    int aoMode=int(mod(floor(settings.oldLens.y/2048.0),4.0));
    bool postLod=mod(settings.oldLens.y,16777216.0)>=8388608.0 && !critical;
    // A fixed spiral copies a nearby silhouette once per tap. Decorrelate
    // neighbouring pixels, with no clock dependence or extra depth taps.
    float rotation=6.2831853*fract(52.982*fract(dot(vec2(pixel),vec2(.06711056,.00583715))));
    vec2 turn=vec2(cos(rotation),sin(rotation));
    mat2 spin=mat2(turn,vec2(-turn.y,turn.x));
    // Sparse, meter-wide screen taps repeat silhouettes of thin posts and
    // window frames across the authored pools. Keep only tight contact there.
    int bands=worldPracticals?1:2;
    for (int band=0; band<bands; ++band) {
        float bandStrength=band==0?(worldPracticals?mix(0.14,0.10,room):mix(0.30,0.10,room)):0.23*(1.0-room);
        if(bandStrength<0.001) continue;
        float radius = band==0 ? mix(worldPracticals?0.095:0.18,0.075,room) : 1.15;
        float projected = radius*scale/position.z;
        float bandFade = smoothstep(1.0,3.0,projected);
        // For finite valid geometry a zero band contributes exactly nothing.
        if ((aoMode==1 || postLod) && bandFade==0.0) continue;
        // Reference policy: crates/plusd-lvc/src/post_lod.rs.
        // Use nested 3/6/12 taps; preserve total weight 12, not exact AO.
        float medium=postLod?smoothstep(2.5,5.0,projected):1.0;
        float high=postLod?smoothstep(6.0,12.0,projected):1.0;
        float sum = 0.0;
        for (int i=0; i<12; ++i) {
            float tapWeight=1.0;
            if(high<1.0){
                float coarse=(i%4==0)?(4.0-2.0*medium):((i%2==0)?2.0*medium:0.0);
                tapWeight=mix(coarse,1.0,high);
                if(tapWeight==0.0) continue;
            }
            float u = (float(i)+0.5)/12.0;
            float angle = (float(i)+0.5*float(band))*2.39996323;
            vec2 spiral;
            if (aoMode==2) {
                vec3 tapDirection = aoSpiralTable[band*12+i];
                spiral = spin*tapDirection.xy*tapDirection.z;
            } else {
                spiral = spin*vec2(cos(angle),sin(angle))*sqrt(u);
            }
            ivec2 offset = ivec2(round(spiral*min(projected,96.0)));
            ivec2 samplePixel = pixel+offset;
            if (all(equal(offset,ivec2(0))) || any(lessThan(samplePixel,ivec2(0)))
                || any(greaterThanEqual(samplePixel,size))) continue;

            float depth = texelFetch(geometry,samplePixel,0).w;
            if (depth<=0.0) continue;
            vec3 delta = vec3(vec2(offset)*depth/scale+slope*(depth-position.z),depth-position.z);
            float distanceSquared = dot(delta,delta);
            float bias = max(0.003,0.018*radius);
            float height = dot(normal,delta)-bias;
            if(distanceSquared>=radius*radius || height<=0.0) continue;
            // A skinned surface only contributes to the short contact band.
            // Large-scale shadowing already comes from the depth maps.
            if(band==1){
                float caster=texelFetch(sceneHDR,samplePixel,0).a;
                if(caster>=3.0 && caster<=6.0) continue;
            }
            float falloff = max(1.0-distanceSquared/(radius*radius),0.0);
            float hemisphere = height * inversesqrt(distanceSquared+bias*bias);
            sum += hemisphere*falloff*falloff*tapWeight;
        }
        obscurance += sum*bandFade*bandStrength;
    }
    return exp(-obscurance);
}

// Thin character layers cannot use the same screen-space AO strength as solid scenery.
float materialAoWeight(float layer) {
    if (layer == 3.0) return 0.55; // cloth
    if (layer == 4.0) return 0.35; // skin
    if (layer == 5.0) return 0.25; // eyes
    if (layer == 6.0) return 0.08; // hair ribbons
    return 1.0;
}

float materialAmbientVisibility(ivec2 pixel, ivec2 size, vec3 position,
                                vec3 normal, float scale, float layer, float room, bool worldPracticals) {
    bool critical=(layer>=3.0 && layer<=6.0) || layer==437.0 || room>0.01 || worldPracticals;
    float rawVisibility = ambientVisibility(pixel, size, position, normal, scale, room, worldPracticals, critical);
    return mix(1.0, rawVisibility, materialAoWeight(layer));
}
