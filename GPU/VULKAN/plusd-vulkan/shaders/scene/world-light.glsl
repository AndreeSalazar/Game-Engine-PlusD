// World diagnostics use primary camera coordinates, including the flipped Y.
vec3 cascadeBands(vec3 p, vec3 sun, vec3 right){
    vec2 plane=vec2(dot(p,right),-dot(p,cross(sun,right)));
    vec3 edge;
    for(int i=0;i<3;i++){
        vec4 c=probeData.shadowCascade[i];
        vec2 d=abs(plane-c.xy)*2./c.z;
        edge[i]=max(d.x,d.y);
    }
    vec3 farBand=vec3(.14,.30,1.)*(1.-smoothstep(.94,.99,edge.z));
    vec3 mid=mix(vec3(.13,.92,.45),farBand,smoothstep(.82,.98,edge.y));
    return mix(vec3(1.,.39,.08),mid,smoothstep(.82,.98,edge.x));
}

// Single scattering over a finite segment. Integrate directional visibility
// in view space. Integrate the local light's chord in world space separately.
vec4 worldAir(vec3 ray,vec3 worldRay,float end,vec3 sun,vec3 right,float rain){
    float path=min(72.,end);
    float density=mix(.0013,.0052,rain);
    float ds=path/12.;
    // Interleave sample distances across adjacent pixels, fixed between frames.
    float jitter=fract(52.982*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715))));
    float stepT=exp(-density*ds);
    float phase=.26+.85*pow(max(0.,dot(ray,sun)),6.);
    BounceLight light=BounceLight(sun,right,vec3(0),skyLight(),keyLight(),0.,0.,false,probeData.shadowCascade);
    float trans=1., lit=0.;
    for(int i=0;i<12;++i){
        vec3 p=ray*((float(i)+jitter)*ds);
        lit+=trans*(1.-stepT)*emitterSun(p,light);
        trans*=stepT;
    }
    vec3 scatter=skyLight()*(1.-trans)*.38+keyLight()*phase*lit*.54;
    vec3 eye=probeData.winterSkyCamera[0].xyz;
    for(int i=0;i<int(probeData.header.z);i++){
        ScenePointLight lamp=probeData.pointLights[i];
        vec3 delta=lamp.positionRadius.xyz-eye;
        float t=dot(delta,worldRay);
        float d2=max(0.,dot(delta,delta)-t*t);
        float radius=min(9.,lamp.positionRadius.w*.55);
        float h=sqrt(max(0.,radius*radius-d2));
        float lo=max(t-h,0.), hi=min(t+h,path);
        if(hi<=lo) continue;
        float mid=.5*(lo+hi);
        if(rainShelter(eye+worldRay*mid)) continue;
        float radial=max(0.,1.-d2/max(radius*radius,.001));
        float energy=min(2.,lamp.colorLumens.w*.0014)*radial*radial/(1.+.5*d2);
        scatter+=lamp.colorLumens.rgb*(energy*(hi-lo)*density*exp(-mid*density));
    }
    return vec4(scatter,trans);
}

// The input HDR history contains the previous primary surface, not a copy
// of the composed framebuffer. Reproject the reflected hit before shading.
vec4 wetScreen(vec3 p,vec3 n,float scale,ivec2 size,vec3 sun,vec3 right,float film,bool allowAtlasFace,out float atlasFaceHit){
    atlasFaceHit=0.;
    if(film<.12 || p.z<.18 || p.z>30.) return vec4(0.);
    vec3 ray=reflect(normalize(p),n);
    ivec2 hit; vec3 q;
    float confidence=waterReflectionHit(p+n*.045,ray,scale,size,hit,q);
    if(confidence<=0.) return vec4(0.);
    if(distance(q,p)<.22) return vec4(0.);
    vec4 source=texelFetch(sceneHDR,hit,0);
    vec3 normal=texelFetch(geometry,hit,0).xyz;
    // An atlas wall shares layer 437 with the wet road. Do not admit
    // a wet receiver as another reflector; input HDR is pre-composition.
    if(dot(normal,ray)>-.025) return vec4(0.);
    if(source.a==437.){
        if(!allowAtlasFace || abs(texelFetch(sceneLight,hit,0).a)>=.12) return vec4(0.);
        // Conservative: non-receiving vertical faces only, never the road itself.
        vec3 up=fogWorldUp(settings.fogUp);
        if(abs(dot(normal,up))>.35) return vec4(0.);
        atlasFaceHit=confidence;
    }
    float reused=0.;
    if(settings.historyValid>.5 &&
       (staticSurface(source.a) || source.a==436.)){
        vec4 prior=reprojectOpaque(q,normal,source.a,size);
        float difference=length(prior.rgb-source.rgb)/max(.06,length(source.rgb));
        reused=.44*prior.a*(1.-smoothstep(.10,.46,difference));
        source.rgb=mix(source.rgb,clamp(prior.rgb,source.rgb-.055,source.rgb+.055),reused);
    }
    vec3 indirect=texelFetch(sceneLight,hit,0).rgb;
    BounceLight light=BounceLight(sun,right,vec3(0),skyLight(),keyLight(),0.,0.,false,probeData.shadowCascade);
    vec3 radiance=source.rgb-max(source.rgb-indirect,vec3(0.))*(1.-emitterSun(q,light));
    float f=.045+.955*pow(1.-clamp(dot(n,-normalize(p)),0.,1.),5.);
    float weight=f*film*confidence*(1.-smoothstep(20.,30.,p.z));
    return vec4(min(max(radiance,vec3(0.)),vec3(4.))*weight,reused);
}
