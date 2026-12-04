// Add the difference between resolved and raw skin light. This preserves shadows
// and other composition already applied to the center sample.
vec3 skinDiffusion(ivec2 pixel, ivec2 size, vec4 center, vec3 rawColor, float scale) {
    vec3 sum=vec3(0.0);
    vec3 total=vec3(1.0);
    for(int i=0;i<16;++i){
        bool outer=i>=8;
        float metres=outer?0.018:0.006;
        float radius=clamp(metres*scale/center.w,0.0,10.0);
        ivec2 samplePixel=pixel+ivec2(round(ring[i%8]*radius));
        if(all(equal(samplePixel,pixel)) || any(lessThan(samplePixel,ivec2(0)))
           || any(greaterThanEqual(samplePixel,size))) continue;
        vec4 sampleColor=texelFetch(sceneHDR,samplePixel,0);
        if(sampleColor.a!=4.0) continue;
        vec4 sampleGeometry=texelFetch(geometry,samplePixel,0);
        float depthGap=abs(sampleGeometry.w-center.w);
        float similarity=smoothstep(0.45,0.96,dot(sampleGeometry.xyz,center.xyz));
        float weight=similarity*(1.0-smoothstep(0.003,0.018,depthGap));
        vec3 profile=outer?vec3(0.27,0.075,0.018):vec3(0.26,0.24,0.16);
        sum+=(sampleColor.rgb-rawColor)*profile*weight;
        total+=profile*weight;
    }
    return sum/total;
}
