// Soft ground contact under low props, faded out above their footprint.
float groundContact(vec3 point) {
    float visibility=1.0;
    for(int i=0;i<int(probeData.header.y);++i) {
        ProbeBlocker box=probeData.blockers[i];
        vec3 d=point-clamp(point,box.lower.xyz,box.upper.xyz);
        visibility=min(visibility,0.27+0.73*smoothstep(0.06,0.53,length(d)));
    }
    // A compact world-space contact term survives off-screen feet. This
    // affects the immediate floor only, independently of the number of lamps.
    if(actorAnchor.w>0.5){
        vec3 delta=point-actorAnchor.xyz;
        float gap=1.0-smoothstep(.025,.21,abs(delta.y));
        visibility*=1.0-.52*gap*exp2(-9.0*dot(delta.xz,delta.xz));
    }
    return visibility;
}

// Trace the finite segment to a reflected luminaire against a soft
// ellipsoid enclosing the torso. Never darken unrelated diffuse lights.
float reflectedLampVisibility(vec3 p,vec3 delta){
    if(actorAnchor.w<0.5) return 1.0;
    vec3 invR=vec3(3.65,1.24,3.65);
    vec3 start=(p-actorAnchor.xyz-vec3(0,.91,0))*invR;
    vec3 dir=delta*invR;
    float t=clamp(-dot(start,dir)/max(dot(dir,dir),1e-6),0.,1.);
    float gap=length(start+t*dir);
    return mix(1.,smoothstep(.68,1.32,gap),smoothstep(.0,.04,t)*(1.-smoothstep(.95,1.,t)));
}

// Broad vertical lobe for wet, uneven pavement. Approximate finite luminaires
// using their direction and effective radius, with shadowed regions excluded.
vec3 wetHighlights(vec3 p,vec3 r) {
    vec3 sum=vec3(0.0);
    vec2 bearing=r.xz/max(length(r.xz),0.001);
    for(int i=0;i<int(probeData.header.z);++i) {
        ScenePointLight lamp=probeData.pointLights[i];
        vec3 delta=lamp.positionRadius.xyz-p;
        float dist=length(delta);
        float gate=1.0-smoothstep(0.45,1.22,dist/lamp.positionRadius.w);
        if(gate<=0.0 || delta.y<=0.0) continue;
        float alignment=dot(bearing,delta.xz/max(length(delta.xz),0.001));
        float height=r.y-delta.y/dist;
        float lobe=exp2(-225.0*max(0.0,1.0-alignment)-7.5*height*height);
        if(lobe*gate<0.001 || !probeVisible(lamp.positionRadius.xyz,p+vec3(0,0.055,0))) continue;
        float visible=reflectedLampVisibility(p,delta);
        if(probeData.localShadow[0].w==float(i+1))
            visible*=spotVisibility(i,p,vec3(0,1,0),1.);
        sum+=lamp.colorLumens.rgb*min(lamp.colorLumens.w*0.0015,1.6)*gate*lobe*visible;
    }
    return sum;
}

// Static world atlas. The top mip has four 960px interiors, each padded by
// 32px at every edge. UV derivatives must be evaluated before wrapping.
vec3 shadeWorldAtlas(vec3 point, inout vec3 n, vec3 uv, vec3 v, vec3 sun, float direct,
                     out vec3 indirect, out vec3 localDirect, out float wetMask, out float rtWeight) {
    rtWeight=-1.0; // legacy/no hit; only a successful enabled world hit writes coverage
    int code = int(round(uv.z));
    vec2 tile = vec2(float(code & 1), float((code >> 1) & 1));
    const float scale = 960.0/2048.0;
    vec2 du = dFdx(uv.xy), dv = dFdy(uv.xy);
    vec2 sampleUV = tile*0.5 + 32.0/2048.0 + fract(uv.xy)*scale;
    vec4 base = textureGrad(characterColor, sampleUV, du*scale, dv*scale);
    vec4 surface = textureGrad(characterSurface, sampleUV, du*scale, dv*scale);
    vec3 dx = dFdx(point), dy = dFdy(point);
    bool coated = (code & 4) != 0;
    // Classify puddles from the geometric normal BEFORE UV normal detail.
    // Authored wet coating remains on all faces, but water pools only upward.
    float upward=clamp(n.y,0.0,1.0);
    float pooling=smoothstep(0.55,0.90,upward);
    float rainfall=precipitation();
    if(coated && rainfall>0.0) {
        for(int i=0;i<int(probeData.header.y);i++){
            ProbeBlocker roof=probeData.blockers[i];
            if(point.y<roof.upper.y && all(greaterThanEqual(point.xz,roof.lower.xz)) &&
               all(lessThanEqual(point.xz,roof.upper.xz))) rainfall=0.0;
        }
    }
    float film = 0.0;
    vec2 slope = surface.rg*2.0-1.0;
    if (coated) {
        // Connected damp patches, with a smoother interface where water pools.
        float field = 0.63*groundNoise(point.xz*0.53) + 0.27*groundNoise(point.xz*1.83)
                    + 0.10*groundNoise(point.xz*7.2);
        film = pooling*smoothstep(0.27,0.62,field+0.12*(1.0-base.a));
        slope *= mix(0.77,0.09,film);
        slope += rainSlopes(point.xz)*rainfall*film*2.2;
    }
    // Inverse UV Jacobian with mirrored island support and a degenerate fallback.
    float det = du.x*dv.y-du.y*dv.x;
    vec3 t = (dx*dv.y-dy*du.y)*sign(det);
    vec3 b = (dy*du.x-dx*dv.x)*sign(det);
    t -= n*dot(n,t);
    if (abs(det)>1e-12 && dot(t,t)>1e-16) {
        t=normalize(t);
        vec3 bitangent = cross(n,t);
        if(dot(bitangent,b)<0.0) bitangent=-bitangent;
        n=normalize(n*sqrt(max(0.025,1.0-dot(slope,slope))) + t*slope.x + bitangent*slope.y);
    }

    float rough=clamp(surface.b,0.12,1.0);
    if(coated) rough=mix(rough*0.82,0.18,film);
    float metal=clamp(surface.a,0.0,1.0);
    // Water fills porous dielectric substrates; metallic pigment keeps its
    // authored spectral reflectance rather than darkening like asphalt.
    float damp=mix(mix(0.46,0.20,film),mix(0.90,0.82,film),metal);
    vec3 albedo=base.rgb*(coated?damp:1.0);
    vec3 diffuse=albedo*(1.0-metal);
    vec3 f0=mix(vec3(0.04),albedo,metal);
    vec3 halfVec=normalize(v+sun+vec3(1e-6));
    float rim=pow(1.0-clamp(dot(v,halfVec),0.0,1.0),5.0);
    vec3 F=mix(f0,vec3(1.0),rim);
    float ggx=min(8.0,dielectricSpec(n,v,sun,rough)/(0.04+0.96*rim));
    vec3 key=(diffuse*(1.0-F)+F*ggx)*max(dot(n,sun),0.0)*direct*keyLight();

    float graze=pow(1.0-clamp(dot(n,v),0.0,1.0),5.0);
    vec3 reflected=reflect(-v,n);
    vec3 hemi=mix(vec3(0.14,0.15,0.19),vec3(0.56,0.64,0.76),0.5+0.5*n.y);
    vec3 env=skyLight()*mix(vec3(0.09,0.12,0.17),vec3(0.65,0.76,1.0),smoothstep(-0.10,0.50,reflected.y));
    // Signed coverage in sceneLight.a. Negative means that the BVH already
    // replaced part of the sky lobe. Legacy suppresses SSR; the opt-in
    // tagged coverage allows only its remaining fraction.
    wetMask=coated ? film*(1.-smoothstep(.24,.57,rough)) : 0.;
#ifdef PLUSD_SOFTWARE_RT
    if(wetMask>.36 && reflected.y>.015 && distance(point,clock_data.eye.xyz)<23.){
        vec3 incoming;
        if(worldRay(point+vec3(0,.015,0),reflected,sun,incoming)){
            float fade=1.-smoothstep(16.,23.,distance(point,clock_data.eye.xyz));
            float coverage=smoothstep(.36,.85,wetMask)*fade;
            env=mix(env,incoming,coverage);
            if((swrt.words[8]&128u)!=0u) rtWeight=coverage;
            wetMask=-wetMask;
        }
    }
#endif
    vec3 spec=env*mix(f0,vec3(1.0),graze)*(1.0-rough)*(0.48+film);
    indirect=(diffuse*skyLight()*hemi+spec)*base.a;
    // Reuse the same material Fresnel reflectance as the directional lobe.
    // The dielectric-only helper would erase the spectral response of metals.
    localDirect=sampleLocalLightsWithF0(point,n,v,diffuse,rough,false,0.55+0.45*film,f0);
    if(coated) {
        float contact=groundContact(point);
        if (rainfall>0.0 && pooling>0.0) {
            vec2 tile=point.xz*2.7;
            vec2 seed=floor(tile);
            vec2 delta=fract(tile)-(.33+.34*vec2(hash(seed),hash(seed+13.)));
            float age=fract(clock_data.seconds*(1.4+.85*hash(seed+24.))+hash(seed+41.));
            float radius=length(delta)+.012*sin(dot(delta,vec2(39.,23.))+age*8.);
            float ring=1.-smoothstep(.006,.036,abs(radius-.31*age));
            float splash=(1.-smoothstep(.02,.072,radius))*(1.-smoothstep(.0,.19,age));
            float range=1.-smoothstep(4.,13.,length(point-clock_data.eye.xyz));
            localDirect+=(indirect+localDirect+vec3(.16,.25,.34))*
                (ring*.19*(1.-age)+splash*.66)*range*rainfall*pooling*(.15+film)*smoothstep(.14,.68,hash(seed+6.));
        }
        if(film>0.01) localDirect+=wetHighlights(point,reflected)*film*(0.36+graze);
        localDirect*=contact;
        indirect*=contact;
        key*=contact;
    }
    return indirect+localDirect+key;
}
