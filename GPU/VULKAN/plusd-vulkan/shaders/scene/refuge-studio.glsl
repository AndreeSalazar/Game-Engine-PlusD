// Local radio bay: analytic ceiling emitter shared by opaque lighting and the fog.
const vec3 refugeStudioCenter=vec3(2.26,2.91,-1.14);
const vec3 refugeStudioColor=vec3(0.22,0.83,0.97);
bool refugeStudioDetail(){ return mod(probeData.serviceLights[0].w,4.0)>1.5; }
bool refugeStudioFocus(){ return mod(probeData.serviceLights[0].w,4.0)>2.5; }
bool nievesPracticals(){ return mod(probeData.serviceLights[0].w,8.0)>=4.0; }

float nievesStormArt(){
    if(probeData.serviceLights[0].w<8.0) return 0.0;
    return smoothstep(0.43,0.86,probeData.winterNight.z)
           *smoothstep(0.48,0.91,probeData.winterNight.x);
}

// The louvers aim toward the receiver rather than the shelving. The source
// remains at the actual ceiling fixture for visibility and shadow geometry.
float refugeStudioBeam(vec3 q){
    float drop=max(0.0,refugeStudioCenter.y-q.y);
    vec2 center=refugeStudioCenter.xz+vec2(-0.32,0.08)*drop;
    vec2 normalized=(q.xz-center)/(vec2(0.59,0.37)+vec2(0.18,0.20)*drop);
    return 1.0-smoothstep(0.36,1.18,length(normalized));
}
bool refugeStudioReady(){
    return probeData.serviceLights[0].x>1.5 &&
           mod(probeData.winterMoonClock.w,8.0)>=4.0 &&
           dot(probeData.refugeDoor.zw,probeData.refugeDoor.zw)>0.5;
}
