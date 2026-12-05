struct IrradianceProbe {
    vec4 positionRadius;
    vec4 directionStrength;
    vec4 color;
};

struct ProbeBlocker {
    vec4 lower;
    vec4 upper;
};

// The vertex shader reads the first three vectors as the prior object pose.
// The fixed remainder is uploaded once per terrain and survives swapchain resize.
layout(set=0,binding=5,std140) uniform SceneProbeData {
    vec4 previousPose[3];
    vec4 header;
    IrradianceProbe probes[16];
    ProbeBlocker blockers[16];
} probeData;

bool probeVisible(vec3 origin, vec3 receiver) {
    vec3 delta=receiver-origin;
    vec3 signs=mix(vec3(-1.0),vec3(1.0),greaterThanEqual(delta,vec3(0.0)));
    vec3 inverse=signs/max(abs(delta),vec3(0.00001));
    for (int i=0; i<int(probeData.header.y); ++i) {
        ProbeBlocker blocker=probeData.blockers[i];
        vec3 a=(blocker.lower.xyz-origin)*inverse;
        vec3 b=(blocker.upper.xyz-origin)*inverse;
        vec3 t0=min(a,b);
        vec3 t1=max(a,b);
        float enter=max(max(t0.x,t0.y),t0.z);
        float exit=min(min(t1.x,t1.y),t1.z);
        if (min(exit,0.998)>max(enter,0.002)) return false;
    }
    return true;
}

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
        if (!probeVisible(probe.positionRadius.xyz,point+normal*0.035)) continue;
        // Occluded probes must not dilute the blend of visible probes.
        total+=weight;
        float angle=dot(normal,probe.directionStrength.xyz);
        float hemisphere=0.08+0.92*max(angle,0.0);
        sum+=probe.color.rgb*(weight*hemisphere*probe.directionStrength.w);
    }

    // Recover a bounded receiving surface response from its ambient RGB.
    vec3 response=clamp(ambient/max(skyLight()*0.43,vec3(0.065)),0.0,0.90);
    vec3 sky=skyLight();
    vec3 sun=keyLight();
    vec3 illumination=0.45*sky+0.55*sun;
    return response*illumination*sum/max(1.0,total);
}
