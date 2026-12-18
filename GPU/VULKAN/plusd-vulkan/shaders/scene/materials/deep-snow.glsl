// One world-space cover patch per sector. Positions, shadows and shading all
// use the same displaced vertices. x/y of the style are forward in XZ.
vec2 deepSnowRamp(float a,float b,float x) {
    float t=clamp((x-a)/(b-a),0.0,1.0);
    return vec2(t*t*(3.0-2.0*t),6.0*t*(1.0-t)/(b-a));
}
vec3 deepSnowStep(vec3 point) {
    if(any(lessThan(point.xz,probeData.winterFootBounds.xy))
       || any(greaterThan(point.xz,probeData.winterFootBounds.zw))) return vec3(0);
    vec3 trough=vec3(0);
    vec3 berm=vec3(0);
    // w>0 uses a different envelope for rubble. Boot prints stay narrower.
    for(int i=0;i<16;++i) {
        vec4 center=probeData.winterFeet[2*i], style=probeData.winterFeet[2*i+1];
        vec2 rel=point.xz-center.xz;
        if(style.z<=0.0 || abs(point.y-center.y)>0.42) continue;
        bool rock=style.w>0.0;
        vec2 size=rock?vec2(clamp(center.w,0.12,1.4),clamp(style.w,0.09,0.65))
                      :vec2(0.106,0.195);
        if(dot(rel,rel)>dot(size,size)*1.88) continue;
        vec2 f=dot(style.xy,style.xy)>0.001?normalize(style.xy):vec2(0,-1);
        vec2 s=vec2(f.y,-f.x);
        vec2 q=vec2(dot(rel,s),dot(rel,f))/size;
        vec2 outsole=deepSnowRamp(-0.64,0.72,q.y);
        float shoe=rock?1.0:0.83+0.23*outsole.x;
        q.x/=shoe;
        float r2=dot(q,q);
        if(r2>=1.76) continue;
        vec2 df=f/size.y;
        vec2 ds=s/(size.x*shoe)-q.x*(rock?0.0:0.23*outsole.y)*df/shoe;
        vec2 gradient=2.0*(q.x*ds+q.y*df);
        vec2 inside=deepSnowRamp(0.16,1.0,r2);
        vec2 rise=deepSnowRamp(0.61,1.10,r2), fall=deepSnowRamp(1.10,1.76,r2);
        float strength=clamp(style.z,0.0,1.0)*(rock?0.78:1.0);
        float recess=-0.108*strength*(1.0-inside.x);
        if(recess<trough.x) trough=vec3(recess,0.108*strength*inside.y*gradient);
        float rim=0.029*strength*rise.x*(1.0-fall.x);
        float slope=0.029*strength*(rise.y*(1.0-fall.x)-rise.x*fall.y);
        if(rim>berm.x) berm=vec3(rim,slope*gradient);
    }
    float fresh=1.0-0.62*smoothstep(2.0,22.0,probeData.winterWeather.y);
    return (trough+berm)*fresh;
}
