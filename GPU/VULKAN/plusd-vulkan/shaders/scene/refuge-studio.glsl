// Local radio bay: analytic ceiling emitter shared by opaque lighting and the fog.
const vec3 refugeStudioCenter=vec3(2.26,2.91,-1.14);
const vec3 refugeStudioColor=vec3(0.22,0.83,0.97);
bool refugeStudioDetail(){ return probeData.serviceLights[0].w>1.5; }
bool refugeStudioReady(){
    return probeData.serviceLights[0].x>1.5 &&
           mod(probeData.winterMoonClock.w,8.0)>=4.0 &&
           dot(probeData.refugeDoor.zw,probeData.refugeDoor.zw)>0.5;
}
