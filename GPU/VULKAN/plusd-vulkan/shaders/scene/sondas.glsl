struct IrradianceProbe {
    vec4 positionRadius;
    vec4 directionStrength;
    vec4 color;
};

// The vertex shader reads the first three vectors as the prior object pose.
// The fixed remainder is uploaded once per terrain and survives swapchain resize.
layout(set=0,binding=5,std140) uniform SceneProbeData {
    vec4 previousPose[3];
    vec4 header;
    IrradianceProbe probes[16];
} probeData;

vec3 sampleIrradiance(vec3 point, vec3 normal, vec3 ambient) {
    if (probeData.header.x<0.5) return vec3(0.0);

    vec3 sum=vec3(0.0);
    float total=0.0;
    for (int i=0; i<int(probeData.header.x); ++i) {
        IrradianceProbe probe=probeData.probes[i];
        vec3 delta=point-probe.positionRadius.xyz;
        float radius=probe.positionRadius.w;
        float radial=1.0-dot(delta,delta)/(radius*radius);
        if (radial<=0.0) continue;

        float weight=radial*radial;
        float angle=dot(normal,probe.directionStrength.xyz);
        float hemisphere=0.08+0.92*max(angle,0.0);
        sum+=probe.color.rgb*(weight*hemisphere*probe.directionStrength.w);
        total+=weight;
    }

    // Recover a bounded receiving surface response from its ambient RGB.
    vec3 response=clamp(ambient/max(skyLight()*0.43,vec3(0.065)),0.0,0.90);
    vec3 sky=skyLight();
    vec3 sun=keyLight();
    vec3 illumination=0.45*sky+0.55*sun;
    return response*illumination*sum/max(1.0,total);
}
