// Bounded practical-light shapes shared between the porch, relay and radio.
float practicalCone(vec3 receiverToLight,vec3 axis,float soft,float core){
    return smoothstep(soft,core,dot(receiverToLight,axis));
}
float practicalSoftSheen(vec3 q,vec3 normal,vec3 view,vec3 source,float roughness){
    float gap=source.y-q.y;
    if(gap<=0.02 || normal.y<0.65) return 0.0;
    // A gently worn, almost planar surface: don't amplify subpixel fibre
    // normals into shiny stripes or divide by a hard grazing threshold.
    vec3 n=normalize(mix(vec3(0,1,0),normal,0.12));
    vec3 mirror=reflect(-view,n);
    float angle=smoothstep(0.025,0.36,mirror.y);
    vec2 projected=q.xz+mirror.xz*(gap/max(mirror.y,0.055));
    vec2 stretch=vec2(0.72,0.48)+vec2(1.30,0.95)*roughness;
    vec2 spot=(projected-source.xz)/stretch;
    float tail=exp(-0.73*dot(spot,spot));
    float smoothness=1.0-smoothstep(0.25,0.86,roughness);
    float wood=0.75+0.25*groundNoise(q.xz*vec2(6.0,10.0));
    return angle*tail*smoothness*wood*smoothstep(0.66,0.98,normal.y);
}
