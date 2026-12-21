// Low-cost world-space occluders for the fixed practical at the workbench.
// Room-local bounds match Construcción para blender/Python/Entornos/make-winter-station.py: Blender (x,y,z) -> (x,z,-y).
// Keep these inside the bevels so the proxies do not extend past the visible mesh.
const vec3 refugeLampCenter=vec3(2.52,1.645,-1.25);

struct LampRay { vec3 start; vec3 dir; vec3 inverse; float end; };

float lampBox(LampRay ray, vec3 center, vec3 halfSize) {
    vec3 a=(center-halfSize-ray.start)*ray.inverse;
    vec3 b=(center+halfSize-ray.start)*ray.inverse;
    vec3 lo=min(a,b), hi=max(a,b);
    float entry=max(max(lo.x,lo.y),lo.z), exit=min(min(hi.x,hi.y),hi.z);
    if(exit<0.0 || entry>ray.end) return 0.0;
    float t=clamp((entry+exit)*0.5,0.0,ray.end);
    vec3 edge=abs(ray.start+t*ray.dir-center)-halfSize;
    // The section of the finite emitter narrows towards the receiver.
    float spread=mix(0.050,0.004,t/(ray.end+0.012));
    return 1.0-smoothstep(-spread,spread,max(max(edge.x,edge.y),edge.z));
}

// Shared box and one world-space visibility function for both receivers and emitters.
float refugeCaseOcclusion(vec3 receiver,vec3 source,vec3 extent){
    if(probeData.refugeCup.w<0.5 || receiver.x<3.12 || receiver.x>3.88 ||
       receiver.y<1.403 || receiver.y>1.94 || abs(receiver.z+1.25)>0.41) return 0.0;
    vec3 center=vec3(3.31+probeData.refugeCup.z,1.548,-1.25);
    vec3 halfSize=vec3(0.122,0.133,0.111);
    vec3 delta=source-receiver;
    float d2=dot(delta,delta);
    if(d2<0.025 || all(lessThan(abs(receiver-center),halfSize+vec3(0.008)))) return 0.0;
    float t=dot(center-receiver,delta)/d2;
    // A projected finite emitter widens the penumbra towards the receiver.
    // Per-axis expansion approximates the source footprint, not scene GI.
    vec3 soft=vec3(0.003)+extent*clamp(t,0.0,0.85);
    vec3 dSign=mix(vec3(-1.0),vec3(1.0),greaterThanEqual(delta,vec3(0.0)));
    vec3 inv=dSign/max(abs(delta),vec3(0.0001));
    vec3 a=(center-halfSize-soft-receiver)*inv;
    vec3 b=(center+halfSize+soft-receiver)*inv;
    vec3 lo=min(a,b),hi=max(a,b);
    float entry=max(0.012,max(max(lo.x,lo.y),lo.z));
    float exit=min(0.985,min(min(hi.x,hi.y),hi.z));
    if(exit<=entry) return 0.0;
    vec3 edge=abs(receiver+delta*((entry+exit)*0.5)-center)-halfSize;
    vec3 fade=smoothstep(-soft,soft,edge);
    float contact=1.0-max(max(fade.x,fade.y),fade.z);
    return contact;
}

float refugeLampVisibility(vec3 receiver, vec3 toLamp, float distanceToLamp) {
    vec3 dir=-toLamp/max(distanceToLamp,0.001);
    vec3 signedDir=mix(vec3(-1),vec3(1),greaterThanEqual(dir,vec3(0)));
    LampRay ray=LampRay(refugeLampCenter,dir,signedDir/max(abs(dir),vec3(0.0001)),
                        max(0.0,distanceToLamp-0.012));
    if(ray.end<=0.001) return 1.0;
    float blocked=0.0;
    // The lamp's opaque foot and cap shape the spill from the glowing glass.
    if(receiver.y<1.52)
        blocked=lampBox(ray,vec3(2.52,1.46,-1.25),vec3(0.128,0.045,0.109));
    if(receiver.y>1.74)
        blocked=lampBox(ray,vec3(2.52,1.79,-1.25),vec3(0.120,0.034,0.105));
    if(receiver.y<1.395) {
        blocked=max(blocked,lampBox(ray,vec3(2.27,1.36,-1.19),vec3(0.780,0.043,0.379)));
        // If the tabletop already blocks the whole ray, no leg could change it.
        if(blocked<0.995 && receiver.y<1.32)
            for(int x=0;x<2;++x) for(int z=0;z<2;++z)
                blocked=max(blocked,lampBox(ray,vec3(1.63+1.28*x,0.92,-0.93-0.52*z),
                                           vec3(0.055,0.412,0.055)));
    }
    float cupX=2.88+probeData.refugeCup.x;
    if(abs(receiver.x-cupX)<0.36 && receiver.z>-1.28 && receiver.y<1.61 &&
       !(abs(receiver.x-cupX)<0.076 && abs(receiver.z+1.01)<0.076 && receiver.y>1.409))
        blocked=max(blocked,lampBox(ray,vec3(cupX,1.47,-1.01),vec3(0.056,0.062,0.056)));
    if(receiver.z<-2.05 && receiver.x>1.68 && blocked<0.995) {
        for(int row=0;row<3;++row) {
            float y=row==0?0.82:(row==1?1.43:2.02);
            blocked=max(blocked,lampBox(ray,vec3(2.85,y,-2.23),vec3(0.779,0.028,0.181)));
            if(receiver.z<-2.12)
                for(int i=0;i<4;++i)
                    blocked=max(blocked,lampBox(ray,vec3(2.25+0.36*i,y+0.16,-2.23),vec3(0.115,0.112,0.115)));
        }
    }
    return 1.0-0.94*blocked;
}
