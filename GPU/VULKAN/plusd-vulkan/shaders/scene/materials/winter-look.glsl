// Static stamps from the scene contact grid. Two packed words per 10m cell.
vec2 winterContacts(vec3 point) {
    vec2 result=vec2(0);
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
            }
        }
    }
    return result;
}

float bootMarks(vec3 point) {
    if(dot(ray,ray)>400.0 || any(lessThan(point.xz,probeData.winterFootBounds.xy))
        || any(greaterThan(point.xz,probeData.winterFootBounds.zw))) return 0.0;
    float stamp=0.0;
    for(int i=0;i<16;++i) {
        vec4 center=probeData.winterFeet[2*i];
        vec4 style=probeData.winterFeet[2*i+1];
        vec3 delta=point-center.xyz;
        if(style.z<=0.0 || abs(delta.y)>0.36 || dot(delta.xz,delta.xz)>0.043) continue;
        float heel=dot(delta.xz,style.xy);
        float side=dot(delta.xz,vec2(style.y,-style.x));
        float r=length(vec2(side/0.082,heel/0.155));
        float tread=mix(0.77,1.0,smoothstep(-0.4,0.55,cos(heel*103.0)));
        stamp=max(stamp,style.z*(1.0-smoothstep(0.63,1.12,r))*tread);
    }
    return stamp;
}
