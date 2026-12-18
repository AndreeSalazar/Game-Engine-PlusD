// Static prop textures share bindings 5/6 with the character atlas, per scene.
float propWrap(float v,int mode) {
    if(mode==1) return clamp(v,0.0,1.0);
    if(mode==2) return 1.0-abs(mod(v,2.0)-1.0);
    return fract(v);
}

vec3 shadeWinterProp(vec3 p,vec3 n,vec3 uv,vec3 view,vec3 sun,float direct,
                     out vec3 indirect,out vec3 localDirect) {
    int code=int(round(uv.z));
    int slot=code % 64;
    int wrap=code / 64;
    vec2 edge=vec2(float(slot % 8),float(slot / 8))*0.125;
    const float scale=224.0/2048.0;
    vec2 sampleUV=edge+16.0/2048.0+scale*vec2(propWrap(uv.x,wrap % 3),propWrap(uv.y,wrap / 3));
    vec2 tx=dFdx(uv.xy)*scale, ty=dFdy(uv.xy)*scale;
    vec4 surface=textureGrad(characterSurface,sampleUV,tx,ty);
    vec3 albedo=textureGrad(characterColor,sampleUV,tx,ty).rgb*tint;
    vec2 slope=surface.rg*2.0-1.0;

    vec3 dx=dFdx(p), dy=dFdy(p);
    vec2 du=dFdx(uv.xy), dv=dFdy(uv.xy);
    float det=du.x*dv.y-du.y*dv.x;
    if(abs(det)>1e-8) {
        vec3 t=(dx*dv.y-dy*du.y)*sign(det);
        vec3 b=(dy*du.x-dx*dv.x)*sign(det);
        vec3 projected=t-n*dot(n,t);
        if(dot(projected,projected)>1e-10) {
            t=normalize(projected);
            vec3 nt=cross(n,t);
            float handed=dot(nt,b)<0.0?-1.0:1.0;
            if(wrap % 3==2 && mod(uv.x,2.0)>1.0) slope.x*=-1.0;
            if(wrap / 3==2 && mod(uv.y,2.0)>1.0) slope.y*=-1.0;
            n=normalize(t*slope.x+nt*handed*slope.y+n*sqrt(max(0.025,1.0-dot(slope,slope))));
        }
    }
    float metal=surface.a;
    float rough=clamp(surface.b,0.12,1.0);
    vec3 diffuse=albedo*(1.0-metal);
    vec3 f0=mix(vec3(0.04),albedo,metal);
    vec3 h=normalize(sun+view+vec3(1e-5));
    float grazing=pow(1.0-clamp(dot(h,view),0.0,1.0),5.0);
    vec3 fresnel=mix(f0,vec3(1.0),grazing);
    float lobe=min(dielectricSpec(n,view,sun,rough)/(0.04+0.96*grazing),4.0);
    vec3 skyTint=mix(vec3(0.19,0.20,0.25),vec3(0.45,0.51,0.60),0.5+0.5*n.y);
    indirect=(diffuse*skyTint+f0*metal*0.08)*skyLight();
    localDirect=sampleLocalLights(p,n,view,diffuse,rough,false);
    return indirect+(diffuse+fresnel*lobe)*max(dot(n,sun),0.0)*direct*keyLight()+localDirect;
}
