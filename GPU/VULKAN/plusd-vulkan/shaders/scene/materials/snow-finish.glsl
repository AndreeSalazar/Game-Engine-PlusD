// Powder, crust and melt are coverage, not three grades applied over the picture.
vec4 snowArtCoverage(vec3 world, vec3 normal, float compacted, float path,
                     float powder, float mound, float wet, float grainPatch) {
    vec3 p=world-probeData.refugeOriginLamp.xyz;
    float local=1.0-smoothstep(15.0,30.0,length(p.xz));
    float thin=1.0-smoothstep(0.035,0.21,mound);
    float slopeWeight=smoothstep(0.74,0.97,normal.y);
    float drift=0.04+0.06*smoothstep(0.05,0.59,probeData.winterWeather.x);
    // Broken drip line at the entrance and damp boots on the compacted approach.
    vec2 melt=vec2((p.x-0.91+0.42*grainPatch)/2.06,(p.z-4.35)/1.71);
    float warm=1.0-smoothstep(0.32,1.08,length(melt));
    float d=smoothstep(0.17,0.62,0.37+0.78*warm+grainPatch*0.25);
    float damp=clamp((warm*d*0.93+wet*compacted*0.41)*slopeWeight*thin,0.0,0.94);
    float crust=smoothstep(0.19,0.76,0.59*compacted+0.45*path+grainPatch*0.23-drift);
    crust*=slopeWeight*thin*(1.0-0.67*powder)*(1.0-damp);
    return vec4(max(0.0,1.0-crust-damp),crust,damp,local);
}
