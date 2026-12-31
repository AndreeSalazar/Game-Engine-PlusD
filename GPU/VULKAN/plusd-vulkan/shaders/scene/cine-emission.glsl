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
vec3 cineEmitterIntegral(vec3 p,vec3 n,vec3 diffuse,uint samples,uint seedOffset,bool coherentSamples){
    if(!swrtEnabled()||swrt.words[5]!=2u||swrt.words[8]==0u||swrt.words[6]==0u)return vec3(0.);
    if(max(diffuse.r,max(diffuse.g,diffuse.b))<0.001)return vec3(0.);
    uint count=swrt.words[6],list=swrt.words[7],base=9u+swrt.words[3]*10u;
    // Coherent quadrature for 4/8 samples: fixed light points are shared
    // between neighbouring receivers, reducing screen-space speckle without
    // mixing a previous frame or claiming a converged Monte Carlo estimator.
    vec3 sampleSeed=coherentSamples?vec3(0.0):p;
    if(list>=uint(swrt.words.length()) || count>(uint(swrt.words.length())-list)/2u || samples>8u)return vec3(0.);
    vec3 sum=vec3(0.);
    for(uint s=0u;s<samples;s++){
        float r=(float(s)+cineRandom(sampleSeed,seedOffset+s*3u+1u))/float(samples);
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
        float u=sqrt(cineRandom(sampleSeed,seedOffset+s*3u+2u)),v=cineRandom(sampleSeed,seedOffset+s*3u+3u);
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

#ifdef PLUSD_CINE_PATH
// Experimental PT subset: two coherent cosine paths, at most two diffuse
// secondary hits per path, one explicit light sample per hit. No specular,
// transmission or temporal accumulation. Keep the original 0/1/2 modes.
vec3 cinePathDiffuse(vec3 p,vec3 n,vec3 diffuse){
    vec3 sum=vec3(0.);
    for(uint path=0u;path<2u;++path){
        vec3 origin=p,normal=n,throughput=diffuse;
        for(uint depth=0u;depth<2u;++depth){
            if(max(throughput.r,max(throughput.g,throughput.b))<.001) break;
            vec3 t=normalize(cross(abs(normal.y)<.95?vec3(0.,1.,0.):vec3(1.,0.,0.),normal));
            vec3 b=cross(normal,t);
            uint seed=271u+path*79u+depth*31u;
            // World-anchored stratification: replace broad coherent patches
            // with locally varying samples, no extra ray requests.
            float xi=cineRandom(origin,seed);
            float u=depth==0u?(float(path)+xi)*.5:xi;
            float phi=6.2831853*cineRandom(origin,seed+1u);
            vec3 ray=normalize(t*(sqrt(u)*cos(phi))+b*(sqrt(u)*sin(phi))+normal*sqrt(1.-u));
            uint tri;vec2 bary;
            if(!swrtFinite(origin+normal*.004,ray,false,12.,384,tri,bary))break;
            float kind=uintBitsToFloat(swrt.words[tri+15u]);
            // Explicit next-event estimation covers emission; don't count it twice.
            if(kind!=438. && kind!=9.)break;
            vec3 a=swrtVec(tri),e=swrtVec(tri+3u)-a,f=swrtVec(tri+6u)-a;
            vec3 hitN=cross(e,f);
            if(dot(hitN,hitN)<1e-14)break;
            hitN=normalize(hitN);
            if(dot(hitN,ray)>0.)hitN=-hitN;
            vec3 hit=a+bary.x*e+bary.y*f;
            float metal=kind==438.?clamp(uintBitsToFloat(swrt.words[tri+10u]),0.,1.):0.;
            vec3 material=clamp(swrtVec(tri+16u),0.,1.)*(1.-metal);
            sum+=throughput*cineEmitterIntegral(hit,hitN,material,1u,seed+7u,true);
            throughput*=material;
            origin=hit;normal=hitN;
        }
    }
    return sum*.5;
}

#endif
// The primary receiver samples a diffuse hemisphere, hits real geometry in
// the static BVH, then evaluates an emissive next-event sample from that hit.
// One indirect diffuse bounce only; emissive hits are excluded here because
// the primary next-event estimator already handles direct emission.
// Resolved detail follows receiver footprint AND range; telephoto retains
// full quality. Direct emissive visibility, ray limits and BVH stay intact.
float cineRayLodBudget(float footprint,float distanceMetres) {
    float lowDetail=smoothstep(.025,.20,footprint)*smoothstep(8.,24.,distanceMetres);
    return mix(16.,4.,lowDetail);
}
vec3 cineDiffuseBounce(vec3 p,vec3 n,vec3 diffuse,float footprint) {
    if(!swrtEnabled()||swrt.words[5]!=2u||(swrt.words[8]&48u)==0u)return vec3(0.);
    if(max(diffuse.r,max(diffuse.g,diffuse.b))<0.02)return vec3(0.);
#ifdef PLUSD_CINE_PATH
    return (swrt.words[8]&48u)==48u?cinePathDiffuse(p,n,diffuse):vec3(0.);
#else
    vec3 t=normalize(cross(abs(n.y)<0.95?vec3(0.,1.,0.):vec3(1.,0.,0.),n));
    vec3 b=cross(n,t);
    vec3 sum=vec3(0.);
    uint bounceSamples=(swrt.words[8]&32u)!=0u?16u:2u;
    bool adaptive=bounceSamples==16u && (swrt.words[8]&64u)!=0u;
    float budget=adaptive?cineRayLodBudget(footprint,distance(p,clock_data.eye.xyz)):float(bounceSamples);
    for(uint j=0u;j<bounceSamples;j++){
        float sampleWeight=clamp(budget-float(j),0.,1.);
        if(sampleWeight<=0.)break;
        // A nested, fixed 16-direction sequence. The transitioning sample
        // gets fractional weight, avoiding a hard sample-count pop.
        uint i=adaptive && budget<16.0?(bitfieldReverse(j)>>28u):j;
        float u=(float(i)+0.5)/float(bounceSamples);
        float phi=2.39996323*float(i)+6.2831853*cineRandom(vec3(0.0),79u);
        vec3 ray=normalize(t*(sqrt(u)*cos(phi))+b*(sqrt(u)*sin(phi))+n*sqrt(1.-u));
        uint tri;vec2 bary;
        if(!swrtFinite(p+n*.004,ray,false,12.,384,tri,bary))continue;
        float kind=uintBitsToFloat(swrt.words[tri+15u]);
        if(kind!=438. && kind!=9.)continue;
        vec3 a=swrtVec(tri),e=swrtVec(tri+3u)-a,f=swrtVec(tri+6u)-a;
        vec3 hit=a+bary.x*e+bary.y*f;
        vec3 hitN=cross(e,f);
        if(dot(hitN,hitN)<1e-14)continue;
        hitN=normalize(hitN);
        if(dot(hitN,ray)>0.)hitN=-hitN;
        float metal=kind==438.?clamp(uintBitsToFloat(swrt.words[tri+10u]),0.,1.):0.;
        vec3 nextDiffuse=clamp(swrtVec(tri+16u),0.,1.)*(1.-metal);
        sum+=sampleWeight*cineEmitterIntegral(hit,hitN,nextDiffuse,bounceSamples>2u?2u:1u,101u+i*13u,true);
    }
    // Cosine hemisphere PDF cancels the primary Lambert cosine/PI term.
    return diffuse*sum/budget;
#endif
}
vec3 cineEmitterLight(vec3 p,vec3 n,vec3 diffuse){
    if(!swrtEnabled()||swrt.words[5]!=2u)return vec3(0.);
    uint samples=swrt.words[8]&15u;
    return samples>0u?cineEmitterIntegral(p,n,diffuse,samples,0u,samples>=4u):vec3(0.);
}
