// Bounded winter surface layer, not a second snowfall or a camera overlay.
const vec2 driftAxis=vec2(0.88,0.48);
const vec2 driftCross=vec2(-0.48,0.88);

float driftHeight(int x,int z) {
    int i=z*17+x;
    return probeData.winterGroundHeight[i/4][i%4];
}

float driftWake(vec3 p) {
    float result=0.0;
    for(int i=0;i<min(4,int(probeData.header.y));++i) {
        vec3 lower=probeData.blockers[i].lower.xyz;
        vec3 upper=probeData.blockers[i].upper.xyz;
        vec2 r=(upper.xz-lower.xz)*0.5;
        vec2 d=p.xz-(upper.xz+lower.xz)*0.5;
        float lee=dot(d,driftAxis)-dot(r,driftAxis);
        float side=abs(dot(d,driftCross)), span=dot(r,abs(driftCross));
        float wake=smoothstep(-0.8,1.3,lee)*(1.0-smoothstep(3.3,10.4,lee))*
                   (1.0-smoothstep(span*0.54,span+0.63,side))*
                   smoothstep(lower.y-0.7,lower.y,p.y)*(1.0-smoothstep(upper.y+0.12,upper.y+1.06,p.y));
        result=max(result,wake);
    }
    return result;
}

float driftDensity(vec3 p, float travel) {
    vec4 box=probeData.winterGroundBox;
    vec2 tile=(p.xz-box.xy)/box.z;
    if(any(lessThan(tile,vec2(0))) || any(greaterThanEqual(tile,vec2(16)))) return 0.0;
    ivec2 i=ivec2(floor(tile));
    vec2 f=fract(tile);
    float floorY=mix(mix(driftHeight(i.x,i.y),driftHeight(i.x+1,i.y),f.x),
                     mix(driftHeight(i.x,i.y+1),driftHeight(i.x+1,i.y+1),f.x),f.y);
    float h=p.y-floorY;
    if(h<0.035 || h>1.50) return 0.0;
    float down=dot(p.xz,driftAxis)-travel*1.12;
    float crosswind=dot(p.xz,driftCross);
    // Long tongues and finer strands move through the same world coordinates.
    float bands=winterSkyNoise(vec2(down*0.104,crosswind*0.66));
    float filament=winterSkyNoise(vec2(down*0.27+9.1,crosswind*2.08+h*2.1));
    float sheet=smoothstep(0.32,0.80,bands*0.72+filament*0.28);
    float top=0.42+0.88*bands;
    float layer=smoothstep(0.035,0.14,h)*(1.0-smoothstep(0.16,top,h));
    vec2 boundary=min(tile,16.0-tile);
    float rim=smoothstep(0.0,1.45,min(boundary.x,boundary.y));
    return sheet*layer*rim*(1.0-0.93*driftWake(p));
}

vec3 compositeDriftingSnow(vec3 color,vec3 origin,vec3 ray,float lengthM) {
    float force=probeData.winterGroundParams.x;
    if(force<0.018 || probeData.winterGroundBox.w<0.5 ||
       any(greaterThan(abs(origin.xz-(probeData.winterGroundBox.xy+vec2(16.0))),vec2(47.0)))) return color;
    float far=min(lengthM,32.0);
    if(far<0.75) return color;
    float ds=(far-0.5)/6.0;
    float sum=0.0;
    for(int i=0;i<6;i++){
        float t=0.5+(float(i)+0.54)*ds;
        sum+=driftDensity(origin+ray*t,probeData.winterContactLook.w);
    }
    float tau=ds*sum*force*0.68;
    vec3 snowLight=vec3(0.67,0.75,0.84);
    return mix(color,snowLight,1.0-exp(-tau));
}
