// Two crossed sets of world-space sheets. Each drop follows the same
// wind shear as its trail. Eye depth clips streaks before composition.
vec3 rainSeed(vec3 key) {
    vec3 p=fract(key*vec3(.1031,.1030,.0973));
    p+=dot(p,p.yxz+33.33);
    return fract((p.xxy+p.yxx)*p.zyx);
}
bool rainShelter(vec3 p) {
    for(int i=0;i<int(probeData.header.y);i++) {
        ProbeBlocker b=probeData.blockers[i];
        if(p.y<b.upper.y && all(greaterThanEqual(p.xz,b.lower.xz)) &&
           all(lessThanEqual(p.xz,b.upper.xz))) return true;
    }
    return false;
}
vec3 rainGlint(vec3 p) {
    vec3 rgb=vec3(.26,.39,.59)+skyLight()*.42;
    for(int i=0;i<int(probeData.header.z);i++) {
        ScenePointLight lamp=probeData.pointLights[i];
        vec3 d=lamp.positionRadius.xyz-p;
        float a=max(0.,1.-dot(d,d)/max(.01,lamp.positionRadius.w*lamp.positionRadius.w));
        rgb+=lamp.colorLumens.rgb*(a*a*min(1.2,lamp.colorLumens.w*.0011));
    }
    return rgb;
}
vec3 composeRain(vec3 radiance,vec4 eye,vec3 ray,float end,float focal,float intensity){
    float cover=cloudCover();
    float t=mod(eye.w,2048.);
    vec2 patchXZ=eye.xz+ray.xz*min(end,65.)-cloudWind();
    float front=weatherField(patchXZ*.00073);
    float rate=intensity*mix(.48,1.,smoothstep(.32,.88,front+cover));
    float curtain=(1.-exp(-.0045*min(end,85.)))*rate*(.34+.58*front);
    vec3 color=mix(radiance,vec3(.16,.245,.38)+skyLight()*.38,curtain);
    vec3 scatter=vec3(0);
    for(int axis=0;axis<2;axis++){
        int n=axis*2;
        float incidence=abs(ray[n]);
        if(incidence<.18) continue;
        float layer=floor(eye[n]/1.75)+(ray[n]>0.?1.:0.);
        float fade=smoothstep(.18,.80,incidence);
        for(int stepIndex=0;stepIndex<8;stepIndex++,layer+=sign(ray[n])){
            float d=(layer*1.75-eye[n])/ray[n];
            if(d>=min(end,17.)) break;
            if(d<.56) continue;
            vec3 p=eye.xyz+ray*d;
            float wind=axis==0?.067:.145;
            vec2 cell=vec2((p[2-n]+wind*p.y)*3.2,p.y*.95+t*(7.9+.7*sin(layer*17.)));
            vec3 rnd=rainSeed(vec3(floor(cell),layer+float(axis)*73.));
            vec2 delta=fract(cell)-(.19+.62*rnd.xy);
            float width=max(.0045,d/focal*2.35);
            float streak=(1.-smoothstep(.16*width,width,abs(delta.x)))*
                         (1.-smoothstep(.016,.055+.115*rnd.z,abs(delta.y)));
            if(streak<.001 || rnd.z>rate || rainShelter(p)) continue;
            float alpha=fade*smoothstep(.56,1.7,d)*(1.-smoothstep(8.,17.,d));
            scatter+=rainGlint(p)*streak*alpha*(.18+.40*rnd.z)*min(1.,.018/width);
        }
    }
    return color+scatter;
}
