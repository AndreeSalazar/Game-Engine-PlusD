// One world-space cover patch per sector. Positions, shadows and shading all
// use the same displaced vertices. x/y of the style are forward in XZ.
vec2 deepSnowRamp(float a,float b,float x) {
    float t=clamp((x-a)/(b-a),0.0,1.0);
    return vec2(t*t*(3.0-2.0*t),6.0*t*(1.0-t)/(b-a));
}
// Smooth union of heel, arch and toe. Return value and analytic derivative in boot space.
vec3 snowSoleOval(vec2 p, vec2 span, float shift) {
    vec2 q=(p-vec2(0,shift))/span;
    return vec3(dot(q,q),2.0*q/span);
}
vec3 snowSoleUnion(vec3 a,vec3 b,float blend) {
    float h=clamp(0.5+0.5*(b.x-a.x)/blend,0.0,1.0);
    return vec3(mix(b.x,a.x,h)-blend*h*(1.0-h),mix(b.yz,a.yz,h));
}
vec3 deepSnowStep(vec3 point) {
    if(any(lessThan(point.xz,probeData.winterFootBounds.xy))
       || any(greaterThan(point.xz,probeData.winterFootBounds.zw))) return vec3(0);
    bool solePolish=probeData.winterContactLook.z>0.5;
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
        bool polished=solePolish && !rock;
        vec2 df=f/size.y;
        float r2;
        vec2 gradient;
        float push=1.0;
        vec2 pushSlope=vec2(0);
        if(polished) {
            vec3 heel=snowSoleOval(q,vec2(0.84,0.53),-0.47);
            vec3 arch=snowSoleOval(q,vec2(0.71,0.64),-0.02);
            vec3 toe=snowSoleOval(q,vec2(1.01,0.57),0.44);
            vec3 sole=snowSoleUnion(snowSoleUnion(heel,arch,0.23),toe,0.31);
            r2=sole.x;
            gradient=sole.y*s/size.x+sole.z*df;
            // A wider, broken berm in front of the boot, not a concentric ring.
            float phase=q.y*5.2+q.x*2.6+dot(center.xz,vec2(13.7,7.1));
            vec2 forward=deepSnowRamp(-0.7,1.05,q.y);
            push=0.60+0.51*forward.x+0.09*sin(phase);
            pushSlope=0.51*forward.y*df+0.09*cos(phase)*(5.2*df+2.6*s/size.x);
        } else {
            q.x/=shoe;
            r2=dot(q,q);
            vec2 ds=s/(size.x*shoe)-q.x*(rock?0.0:0.23*outsole.y)*df/shoe;
            gradient=2.0*(q.x*ds+q.y*df);
        }
        float outer=polished?1.85:1.76;
        if(r2>=outer) continue;
        vec2 inside=deepSnowRamp(polished?0.02:0.16,polished?1.24:1.0,r2);
        vec2 rise=deepSnowRamp(polished?0.79:0.61,1.14,r2), fall=deepSnowRamp(1.14,outer,r2);
        float oldWeather=1.0-0.62*smoothstep(2.0,22.0,probeData.winterWeather.y);
        float strength=clamp(style.z,0.0,1.0)*(rock?0.78*oldWeather:1.0);
        // For boots w is negative hardness; positive w still means a rubble stamp.
        float hardness=clamp(-style.w,0.0,1.0);
        float depth=(polished?0.085*clamp(center.w,0.72,1.18):0.108)*strength*mix(1.0,0.26,hardness);
        // Wind settles snow on the upwind edge first. It raises the floor, rather
        // than scaling the whole cavity or changing which terrain is solid.
        float deposit=rock?0.0:probeData.winterFootFill[i/4][i%4];
        vec2 upwind=-vec2(0.88,0.48);
        float projected=dot(rel,upwind)/0.26;
        float fill=deposit*(1.0+0.26*clamp(projected,-1.0,1.0));
        vec2 fillSlope=abs(projected)<1.0?deposit*upwind:vec2(0);
        float cavity=depth*(1.0-inside.x)-fill;
        float edge=0.003;
        float lip=clamp(cavity/edge,0.0,1.0);
        float remaining=cavity>edge?cavity-edge*0.5:0.5*edge*lip*lip;
        // Keep the original profile when there is no fill yet.
        if(fill<=0.0) {remaining=cavity;lip=1.0;}
        float recess=-remaining;
        if(recess<trough.x) trough=vec3(recess,lip*(depth*inside.y*gradient+fillSlope));
        float shape=rise.x*(1.0-fall.x);
        float settle=1.0-smoothstep(0.002,max(0.003,depth*0.6),deposit);
        float lift=0.026*strength*mix(1.0,0.15,hardness)*settle;
        float rim=lift*shape*push;
        float slope=lift*(rise.y*(1.0-fall.x)-rise.x*fall.y)*push;
        if(rim>berm.x) berm=vec3(rim,slope*gradient+lift*shape*pushSlope);
    }
    return trough+berm;
}

// Same local analytic surface for opaque terrain, shadows and burst contacts.
// inputs: packed path, feather weight, base thickness.
// return height offset and its relief derivatives (base normals already contain the cover slopes).
vec3 deepSnowSurface(vec3 point, vec3 inputs) {
    float edge=clamp(inputs.y,0.0,1.0);
    float gain=1.0-0.29*clamp(inputs.x,0.0,1.0);
    vec3 relief=probeData.winterContactLook.y>0.5?deepSnowStep(point):vec3(0);
    return vec3(mix(-0.007,inputs.z+gain*relief.x,edge),edge*gain*relief.yz);
}
