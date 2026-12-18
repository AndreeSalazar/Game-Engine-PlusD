// Static stamps from the scene contact grid. Two packed words per 10m cell.
vec4 winterContacts(vec3 point) {
    // X: ambient contact, Y: legacy brim, Z: lee drift, W: eroded contact core.
    vec4 result=vec4(0);
    bool detail=probeData.winterContactLook.x>0.5;
    vec2 wind=winterWindAxis();
    for(int sector=0;sector<2;++sector) {
        vec2 origin=sector==0?probeData.winterOrigins.xy:probeData.winterOrigins.zw;
        vec2 cell=floor((point.xz-origin)*0.1);
        if(any(lessThan(cell,vec2(0))) || any(greaterThanEqual(cell,vec2(16)))) continue;
        int index=sector*512+(int(cell.y)*16+int(cell.x))*2;
        uvec2 bin=probeData.winterCells[index/4].xy;
        if(index%4==2) bin=probeData.winterCells[index/4].zw;
        for(int i=0;i<2;++i) {
            uint row=bin[i];
            while(row!=0u) {
                int id=int(row&255u)-1;
                row>>=8;
                vec4 center=probeData.winterContacts[2*id];
                vec4 params=probeData.winterContacts[2*id+1];
                vec2 delta=(point.xz-center.xz)*params.xy;
                float r2=dot(delta,delta);
                float grounded=1.0-smoothstep(0.05,1.0,abs(point.y-center.y)*params.z);
                result.x=max(result.x,center.w*grounded*(1.0-smoothstep(0.10,1.0,r2)));
                float drift=(1.0-smoothstep(0.69,1.72,r2))*smoothstep(0.12,0.54,r2);
                result.y=max(result.y,drift*grounded*params.w);
                if(detail && r2<1.72) {
                    float lee=smoothstep(-0.28,0.74,dot(delta,wind));
                    float shoulder=smoothstep(0.16,0.52,r2)*(1.0-smoothstep(0.84,1.72,r2));
                    float scour=1.0-smoothstep(0.13,0.68,r2);
                    result.z=max(result.z,shoulder*lee*grounded*params.w);
                    result.w=max(result.w,scour*(1.0-0.48*lee)*grounded*center.w);
                }
            }
        }
    }
    return result;
}

// Recent boots and persistent debris use a single bounded packet. Debris has
// a positive lateral width; the longitudinal radius is stored in center.w.
// Boots instead put pressure in center.w and negative hardness in style.w.
struct SnowMarks {
    float boot;
    float tread;
    float rut;
    float rim;
    float contact;
    float bootRim;
    vec2 slope;
};
SnowMarks winterMarks(vec3 point, bool rubble) {
    SnowMarks result=SnowMarks(0.0,0.0,0.0,0.0,0.0,0.0,vec2(0.0));
    float texel=max(length(dFdx(point.xz)),length(dFdy(point.xz)));
    float range2=dot(ray,ray);
    if(range2>529.0 || any(lessThan(point.xz,probeData.winterFootBounds.xy))
        || any(greaterThan(point.xz,probeData.winterFootBounds.zw))) return result;
    float fade=1.0-smoothstep(169.0,529.0,range2);
    for(int i=0;i<16;++i) {
        vec4 center=probeData.winterFeet[2*i];
        vec4 style=probeData.winterFeet[2*i+1];
        vec3 delta=point-center.xyz;
        if(style.z<=0.0) continue;
        if(style.w<=0.0) {
            if(rubble || abs(delta.y)>0.36 || dot(delta.xz,delta.xz)>0.043) continue;
            float heel=dot(delta.xz,style.xy);
            float side=dot(delta.xz,vec2(style.y,-style.x));
            float r=length(vec2(side/0.082,heel/0.155));
            float tread=mix(0.77,1.0,smoothstep(-0.4,0.55,cos(heel*103.0)));
            float hard=clamp(-style.w,0.0,1.0);
            float original=0.085*clamp(center.w,0.72,1.18)*mix(1.0,0.26,hard);
            float fill=probeData.winterFootFill[i/4][i%4]
                *(1.0+0.26*clamp(dot(delta.xz,-vec2(0.88,0.48))/0.26,-1.0,1.0));
            float printStrength=style.z*mix(1.0,0.54,hard)
                *(1.0-smoothstep(0.004,original*0.68,fill));
            result.boot=max(result.boot,printStrength*(1.0-smoothstep(0.63,1.12,r))*tread);
            if(probeData.winterContactLook.z>0.5) {
                // Stepped herringbone moulded into the bottom; fade before it goes sub-pixel.
                float resolved=1.0-smoothstep(0.006,0.021,texel);
                float bars=smoothstep(-0.12,0.59,cos(heel*120.0+abs(side)*82.0));
                float edges=smoothstep(0.007,0.020,abs(side))*(1.0-smoothstep(0.058,0.078,abs(side)));
                float core=1.0-smoothstep(0.60,0.98,r);
                result.tread=max(result.tread,resolved*edges*bars*core*printStrength*fade);
                float front=smoothstep(-0.063,0.179,heel);
                float lift=front*(1.0-smoothstep(0.14,0.65,hard))*printStrength;
                float ring=smoothstep(0.87,1.07,r)*(1.0-smoothstep(1.10,1.30,r));
                result.bootRim=max(result.bootRim,lift*ring*fade);
            }
            continue;
        }
        if(abs(delta.y)>0.44) continue;
        vec2 axis=dot(style.xy,style.xy)>0.001?normalize(style.xy):vec2(1,0);
        vec2 crossAxis=vec2(axis.y,-axis.x);
        vec2 size=vec2(clamp(center.w,0.12,1.40),clamp(style.w,0.09,0.65));
        vec2 p=vec2(dot(delta.xz,axis),dot(delta.xz,crossAxis))/size;
        float r2=dot(p,p);
        if(r2>=1.58) continue;
        float local=rubble?smoothstep(-0.025,0.025,delta.y)*(1.0-smoothstep(0.025,0.17,delta.y)):
            1.0-smoothstep(0.085,0.44,abs(delta.y));
        float weight=style.z*local*fade;
        float cavity=weight*(1.0-smoothstep(0.30,1.00,r2));
        float rim=weight*smoothstep(0.52,0.91,r2)*(1.0-smoothstep(0.98,1.58,r2));
        result.rim=max(result.rim,rim);
        if(cavity>result.rut) {
            result.rut=cavity;
            float bowl=1.0-smoothstep(0.22,1.16,r2);
            result.slope=weight*bowl*(axis*p.x*0.038/size.x+crossAxis*p.y*0.057/size.y);
        }
        // A short/squat stamp denotes a landing or resting footprint rather
        // than a scrape. Only this compact contact darkens indirect light.
        float contactWeight=mix(0.32,1.0,1.0-smoothstep(0.25,0.70,size.x-size.y));
        float contact=weight*contactWeight*(1.0-smoothstep(0.04,1.02,r2));
        result.contact=max(result.contact,contact);
    }
    result.boot*=fade;
    return result;
}
