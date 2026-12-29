// Static explicit emissive triangle next-event estimate, with world-space visibility.
// This is NOT multi-bounce path tracing. Budget exhaustion blocks the sample;
// never return a light leak merely because a traversal was incomplete.
bool cineVisible(vec3 origin,vec3 dir,float limit){
    uint count=swrt.words[3],base=9u+count*10u,i=0u;
    bvec3 parallel=lessThan(abs(dir),vec3(1e-9));
    vec3 inv=1./mix(dir,vec3(1.),parallel);
    for(int visit=0;visit<384 && i<count;visit++){
        uint at=9u+i*10u;
        if(!swrtBox(origin,inv,parallel,swrtVec(at),swrtVec(at+3u),limit)){
            i=swrt.words[at+6u];continue;
        }
        uint first=swrt.words[at+7u],n=swrt.words[at+8u];
        for(uint j=0u;j<n;j++){
            float closest=limit;vec2 bary;
            if(swrtTriangle(origin,dir,base+(first+j)*20u,closest,bary))return false;
        }
        i++;
    }
    return i==count;
}
float cineRandom(vec3 p,uint seed){
    uvec3 cell=floatBitsToUint(floor(p*80.0));
    uint h=cell.x*1664525u^cell.y*1013904223u^cell.z*2246822519u^seed*747796405u;
    h^=h>>16;h*=2246822519u;h^=h>>13;h*=3266489917u;h^=h>>16;
    return float(h>>8)*(1.0/16777216.0);
}
vec3 cineEmitterLight(vec3 p,vec3 n,vec3 diffuse){
    if(!swrtEnabled()||swrt.words[5]!=2u||swrt.words[8]==0u||swrt.words[6]==0u)return vec3(0.);
    if(max(diffuse.r,max(diffuse.g,diffuse.b))<0.001)return vec3(0.);
    uint count=swrt.words[6],list=swrt.words[7],samples=swrt.words[8],base=9u+swrt.words[3]*10u;
    // Coherent quadrature for 4/8 samples: fixed light points are shared
    // between neighbouring receivers, reducing screen-space speckle without
    // mixing a previous frame or claiming a converged Monte Carlo estimator.
    vec3 sampleSeed=samples>=4u?vec3(0.0):p;
    if(list>=uint(swrt.words.length()) || count>(uint(swrt.words.length())-list)/2u || samples>8u)return vec3(0.);
    vec3 sum=vec3(0.);
    for(uint s=0u;s<samples;s++){
        float r=(float(s)+cineRandom(sampleSeed,s*3u+1u))/float(samples);
        uint lo=0u,hi=count-1u;
        for(int k=0;k<17 && lo<hi;k++){
            uint mid=(lo+hi)/2u;
            if(r<uintBitsToFloat(swrt.words[list+mid*2u+1u]))hi=mid;else lo=mid+1u;
        }
        uint t=base+swrt.words[list+2u*lo]*20u;
        float end=uintBitsToFloat(swrt.words[list+2u*lo+1u]);
        float begin=lo>0u?uintBitsToFloat(swrt.words[list+2u*(lo-1u)+1u]):0.;
        float probability=end-begin;
        if(probability<=0.)continue;
        vec3 a=swrtVec(t),e=swrtVec(t+3u)-a,f=swrtVec(t+6u)-a;
        vec3 c=cross(e,f);float area=0.5*length(c);
        if(area<=1e-10)continue;
        float u=sqrt(cineRandom(sampleSeed,s*3u+2u)),v=cineRandom(sampleSeed,s*3u+3u);
        vec3 target=a+u*(1.-v)*e+u*v*f;
        vec3 d=target-p;float d2=dot(d,d);
        if(d2<0.0004)continue;
        vec3 dir=d*inversesqrt(d2);
        float receive=max(dot(n,dir),0.);
        float emit=max(dot(normalize(c),-dir),0.);
        if(receive*emit<=0.)continue;
        vec3 origin=p+n*.003;
        vec3 leg=target-origin;float len=length(leg);
        if(len<=.006||!cineVisible(origin,leg/len,len-.004))continue;
        vec3 sampleColor=swrtVec(t+16u)*diffuse*(receive*emit*area/(3.14159265*d2*probability));
        // Bounded firefly limiter. Deliberately biased pending temporal estimator.
        sampleColor*=min(1.,1.5/max(.0001,max(sampleColor.r,max(sampleColor.g,sampleColor.b))));
        sum+=sampleColor;
    }
    return sum/float(samples);
}
