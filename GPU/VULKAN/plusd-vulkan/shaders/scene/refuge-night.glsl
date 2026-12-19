// Cheap valley layer: one analytic low-height interval, sampled in world space.
bool winterNightCycle(){ return dot(probeData.winterMoonClock.xyz,probeData.winterMoonClock.xyz)>0.5; }

vec3 winterNightSky(vec3 sky, vec3 ray){
    float night=probeData.winterNight.x;
    float storm=probeData.winterNight.z;
    float elevation=max(ray.y,0.0);
    float coast=exp(-elevation*5.8);
    vec3 dark=mix(vec3(0.003,0.010,0.030),vec3(0.030,0.064,0.128),coast);
    float sunset=exp(-18.0*abs(ray.y-0.13))*(1.0-0.72*storm);
    vec3 twilight=mix(vec3(0.053,0.119,0.237),vec3(0.31,0.20,0.21),coast);
    twilight+=vec3(0.36,0.105,0.025)*sunset;
    vec3 moon=probeData.winterMoonClock.xyz;
    float facing=max(dot(ray,moon),0.0);
    float disc=smoothstep(0.99990,0.99996,facing);
    float clarity=1.0-smoothstep(0.15,0.67,storm);
    dark+=vec3(0.47,0.67,0.99)*(disc*0.88+0.073*pow(facing,75.0))*clarity;
    if(night>0.8 && clarity>0.05 && ray.y>0.18){
        vec2 chart=vec2(atan(ray.x,ray.z),ray.y)*119.0;
        vec2 cell=floor(chart);
        float chance=winterSkyNoise(cell*vec2(1.137,2.177));
        vec2 center=vec2(0.30,0.69)+vec2(chance-0.5,0.5-chance)*0.26;
        float point=1.0-smoothstep(0.026,0.20,length(fract(chart)-center));
        dark+=vec3(0.26,0.36,0.50)*point*step(0.84,chance)*clarity*smoothstep(0.18,0.36,ray.y);
    }
    float day=smoothstep(0.38,0.84,skyLight().b)*(1.0-night);
    vec3 visible=mix(twilight,dark,night);
    if(winterCloudFront()) visible=mix(visible,sky*(night>0.0?0.72:0.93),0.13+0.42*storm);
    if(mod(probeData.winterMoonClock.w,8.0)>=4.0){
        // The three color keys interpolate through weather and time, never a screen tint.
        vec3 ink=vec3(0.82,0.91,1.06);
        vec3 stormKey=vec3(0.77,0.95,1.01);
        visible*=mix(mix(vec3(1.03,0.92,0.99),ink,night),stormKey,storm*0.75);
    }
    return mix(visible,sky,day);
}

vec3 winterNightDepth(vec3 color,vec3 origin,vec3 ray,float endM,float room){
    float storm=probeData.winterNight.z,night=probeData.winterNight.x;
    if(mod(probeData.winterMoonClock.w,2.0)<0.5 || endM<3.0 || room>0.98) return color;
    float cap=probeData.winterNight.y+2.1+4.0*storm;
    if(origin.y>cap && ray.y>=0.0) return color;
    float a=3.0,b=min(endM,128.0);
    if(ray.y>0.001) b=min(b,(cap-origin.y)/ray.y);
    else if(ray.y< -0.001) a=max(a,(cap-origin.y)/ray.y);
    if(b<=a) return color;

    vec3 p=origin+ray*mix(a,b,0.52);
    vec2 flow=vec2(dot(p.xz,vec2(0.88,0.48))-probeData.winterNight.w*0.68,
                   dot(p.xz,vec2(-0.48,0.88)));
    float bank=winterSkyNoise(flow*vec2(0.08,0.22));
    float height=1.0-smoothstep(cap-2.5,cap+0.10,p.y);
    float depth=(b-a)*(0.0035*night+storm*0.048)*(0.22+1.45*bank*bank)
                *mix(0.28,1.0,height);
    float transmission=exp(-depth);
    vec3 air=skyLight()*mix(vec3(0.36,0.46,0.59),vec3(0.36,0.52,0.76),night);
    float key=nievesStormArt();
    air=mix(air,air*vec3(0.72,0.90,1.11),key*0.60);
    return mix(color,air,(1.0-transmission)*(1.0-room));
}
