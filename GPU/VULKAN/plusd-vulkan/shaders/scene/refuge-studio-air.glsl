vec3 refugeStudioAir(vec3 color,vec3 origin,vec3 ray,float depth){
    if(!refugeStudioReady()) return color;
    vec3 p=origin-probeData.refugeOriginLamp.xyz;
    if(any(greaterThan(abs(p.xz),vec2(5.8,4.4)))) return color;
    vec3 signs=mix(vec3(-1),vec3(1),greaterThanEqual(ray,vec3(0)));
    vec3 inv=signs/max(abs(ray),vec3(0.0001));
    vec3 a=(vec3(0.86,0.56,-2.43)-p)*inv;
    vec3 b=(vec3(3.68,2.92,0.28)-p)*inv;
    vec3 lo=min(a,b),hi=max(a,b);
    float start=max(0.03,max(lo.x,max(lo.y,lo.z)));
    float end=min(depth,min(hi.x,min(hi.y,hi.z)));
    if(end<=start) return color;
    float ds=(end-start)/3.0;
    bool focus=refugeStudioFocus();
    float storm=focus?nievesStormArt():0.0;
    float total=0.0;
    for(int i=0;i<3;++i){
        vec3 q=p+ray*(start+(float(i)+0.5)*ds);
        float fall=refugeStudioCenter.y-q.y;
        vec2 stretch=vec2(0.66,0.39)+vec2(0.28,0.34)*fall;
        vec2 footprint=abs(q.xz-refugeStudioCenter.xz)/stretch;
        float cone=1.0-smoothstep(0.49,1.0,max(footprint.x,footprint.y));
        if(focus){
            float height=smoothstep(0.60,1.20,q.y);
            float shelfFade=mix(1.0,smoothstep(0.95,1.55,q.y),storm);
            cone=pow(max(0.0,refugeStudioBeam(q)),1.0+0.68*storm)*height*shelfFade;
        }
        float density=0.62+0.53*winterSkyNoise(q.xz*3.1+q.y*vec2(2.4,-1.8));
        total+=cone*density*(0.78-0.20*smoothstep(0.4,2.3,fall));
    }
    return mix(color,refugeStudioColor*(focus?0.61:0.77),1.0-exp(-ds*total*(focus?(0.215+0.14*storm):0.32)));
}
