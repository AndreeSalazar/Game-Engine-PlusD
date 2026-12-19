// One local atmospheric interval at the porch, cut by the first opaque
// surface. Not a fullscreen tint, decal, shadow map, or extra Vulkan pass.
vec3 stormPorchAir(vec3 color,vec3 origin,vec3 ray,float sceneDepth){
    float storm=nievesStormArt();
    if(storm<0.001 || dot(probeData.refugeDoor.zw,probeData.refugeDoor.zw)<0.5) return color;
    vec3 p=origin-probeData.refugeOriginLamp.xyz;
    if(dot(p.xz,p.xz)>625.0) return color;
    vec3 inv=mix(vec3(-1),vec3(1),greaterThanEqual(ray,vec3(0)))/max(abs(ray),vec3(0.0001));
    vec3 a=(vec3(-1.45,0.05,2.81)-p)*inv;
    vec3 b=(vec3(3.45,2.81,7.10)-p)*inv;
    vec3 lo=min(a,b),hi=max(a,b);
    float start=max(0.035,max(max(lo.x,lo.y),lo.z));
    float end=min(sceneDepth,min(min(hi.x,hi.y),hi.z));
    if(end<=start) return color;
    float stepSize=(end-start)/3.0;
    float weight=0.0;
    for(int i=0;i<3;++i){
        vec3 q=p+ray*(start+(float(i)+0.5)*stepSize);
        float fall=max(0.0,2.86-q.y);
        vec2 axis=vec2(0.96,2.95)+fall*vec2(0.02,0.55);
        vec2 n=(q.xz-axis)/(vec2(0.55,0.38)+fall*vec2(0.62,0.63));
        float cone=exp(-1.46*dot(n,n))*smoothstep(0.05,0.48,fall);
        float bounds=smoothstep(2.81,3.22,q.z)*(1.0-smoothstep(5.72,7.1,q.z))
                    *(1.0-smoothstep(1.78,2.42,abs(q.x-0.97)))*smoothstep(0.06,0.42,q.y);
        vec2 advect=q.xz*vec2(0.85,1.17)+vec2(-0.84,0.33)*probeData.winterNight.w;
        float gust=winterSkyNoise(advect+vec2(q.y*0.43,-q.y*0.62));
        weight+=cone*bounds*(0.36+0.88*gust*gust);
    }
    float scatter=1.0-exp(-weight*stepSize*storm*0.54);
    return color+vec3(0.63,0.325,0.129)*scatter;
}
