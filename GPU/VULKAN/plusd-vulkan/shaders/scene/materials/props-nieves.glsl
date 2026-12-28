// Static prop textures share bindings 5/6 with the character atlas, per scene.
#include "prop-atlas.glsl"

// Smooth, filtered metre-space detail across the scan's UV seams.
float scanGrain(vec3 p,vec3 n,float frequency) {
    vec3 w=pow(abs(n),vec3(4.0));
    w/=max(dot(w,vec3(1.0)),0.001);
    return dot(w,vec3(groundNoise(p.zy*frequency+vec2(3.1,5.3)),
                      groundNoise(p.xz*frequency),
                      groundNoise(p.xy*frequency+vec2(23.4,6.7))));
}
vec3 shadeWinterProp(vec3 p,vec3 n,vec3 uv,vec3 view,vec3 sun,float direct,bool scan,
                     out vec3 indirect,out vec3 localDirect,out float reflectionMaterial) {
    reflectionMaterial=0.0;
    vec3 geo=n;
    float exposedSky=n.y;
    int code=int(round(uv.z));
    float scale;
    int wrap;
    vec2 sampleUV=propAtlasUV(uv,scale,wrap);
    vec2 tx=dFdx(uv.xy)*scale, ty=dFdy(uv.xy)*scale;
    vec4 surface=textureGrad(characterSurface,sampleUV,tx,ty);
    vec4 base=textureGrad(characterColor,sampleUV,tx,ty);
    if(propMaskReject(base,uv)) discard;
    vec3 albedo=base.rgb*tint;
    // Model viewer: isolate imported albedo from lighting and normal maps.
    if(clock_data.material_view==12.0 && surface_type==17.0) {
        indirect=albedo;
        localDirect=vec3(0.0);
        return albedo;
    }
    // The authored work map is uncoated paper, not a plastic diffuser.
    bool deskPaper=surface_type==434.0 && refugeStudioFocus() && refugeStudioReady();
    if(deskPaper) albedo*=0.53+0.07*scanGrain(p,geo,84.0);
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
    if(surface_type==432.0){
        // Enamel has a narrower lobe than bare wood, with subtly worn bands.
        float wear=scanGrain(p,geo,92.0);
        rough=mix(0.29,0.49,smoothstep(0.36,0.72,wear));
    }
    if(deskPaper) rough=0.97;
    float absorption=1.0;
    if(scan) {
        float h=(uv.z-float(code))*2.4-0.06;
        // Fade at the boundary instead of whitening the entire rock.
        float width=0.19+(groundNoise(p.xz*6.2)-0.5)*0.13;
        float toe=1.0-smoothstep(0.025,width,h);
        float luma=dot(albedo,vec3(0.2126,0.7152,0.0722));
        float powder=smoothstep(0.27,0.62,luma)*smoothstep(-0.10,0.68,exposedSky);
        vec3 floorSnow=textureGrad(groundColor,p.xz/3.0,dFdx(p.xz)/3.0,dFdy(p.xz)/3.0).rgb;
        float grains=scanGrain(p,geo,mix(20.0,33.0,powder));
        float chips=scanGrain(p,geo,8.7);
        float mineral=1.0-powder;
        albedo=mix(albedo,floorSnow*(0.87+0.14*chips),toe*0.82)
                  *(0.87+0.26*grains+mineral*(chips-0.5)*0.13);
        n=detailNormal(normalize(mix(n,geo,toe*0.50)),(grains-0.5)*mix(0.0038,0.0014,powder)
                   + (chips-0.5)*0.006,dx,dy);
        rough=mix(clamp(rough+(chips-0.5)*0.17,0.40,0.96),0.90,max(toe,powder*0.83));
        metal*=1.0-max(toe,powder);
        absorption=1.0-0.24*(1.0-smoothstep(-0.008,0.093,h))*(0.64+0.36*chips);
    }
    if(probeData.winterContactLook.x>0.5) {
        vec4 contact=winterContacts(p);
        float dust=clamp(contact.z*(0.5+0.5*smoothstep(-0.15,0.78,n.y)),0.0,0.44);
        // Catch on upper faces, not on walls, bare undersides or metal.
        float flakes=0.66*groundNoise(p.xz*1.9+vec2(p.y*0.7,-3.8))
                     +0.34*groundNoise(p.xz*6.7+vec2(8.4,p.y*1.1));
        float mask=smoothstep(0.46,0.77,flakes);
        float settled=smoothstep(0.57,0.92,exposedSky)*(1.0-smoothstep(0.08,0.31,metal));
        float lid=mask*settled*mix(0.53,0.77,smoothstep(0.0,19.0,probeData.winterWeather.y));
        float coat=max(dust,lid)*(scan?0.57:1.0);
        albedo=mix(albedo,vec3(0.63,0.74,0.86)*(0.92+0.15*flakes),coat);
        rough=mix(rough,0.91,coat);
        metal*=1.0-coat;
    }
    // Five bits each fit exactly as an integer in the existing RGBA16F alpha.
    if(surface_type==17.0 && clock_data.material_view>=18.0 && clock_data.material_view<=20.0)
        reflectionMaterial=1.0+round(31.0*rough)+32.0*round(31.0*metal);
#ifdef PLUSD_SOFTWARE_RT
    int rtMode=int(clock_data.material_view);
    bool rayMode=surface_type==17.0 && rtMode>=21 && rtMode<=24 && swrtEnabled() && swrt.words[5]==0u;
    uint hitTriangle;vec2 hitBary;
    if(rayMode && (rtMode==21 || rtMode==23) && dot(geo,sun)>0.0){
        if(swrtTrace(p+geo*0.001,sun,true,hitTriangle,hitBary)) direct=0.0;
    }
    vec3 reflected=vec3(0.0);
    float reflective=metal*(1.0-smoothstep(0.20,0.58,rough));
    if(rayMode && rtMode>=22 && reflective>0.01){
        vec3 r=reflect(-view,n);
        if(dot(r,geo)>0.0 && swrtTrace(p+geo*0.001,r,false,hitTriangle,hitBary)){
            uint t=hitTriangle;
            vec2 uv0=swrtUv(t+9u),uv1=swrtUv(t+11u),uv2=swrtUv(t+13u);
            vec2 hitUv=uv0*(1.0-hitBary.x-hitBary.y)+uv1*hitBary.x+uv2*hitBary.y;
            float hitScale;int hitWrap;
            vec2 atlasUV=propAtlasUV(vec3(hitUv,uintBitsToFloat(swrt.words[t+15u])),hitScale,hitWrap);
            vec3 hitColor=textureLod(characterColor,atlasUV,1.0).rgb*swrtVec(t+16u);
            vec3 hNormal=cross(swrtVec(t+3u)-swrtVec(t),swrtVec(t+6u)-swrtVec(t));
            hNormal=normalize(hNormal)*(-sign(dot(hNormal,r)));
            reflected=hitColor*(0.35*skyLight()+0.65*keyLight()*max(dot(hNormal,sun),0.0))*reflective;
            if(rtMode==24){
                indirect=vec3(0.0);localDirect=vec3(0.0);
                return hitColor;
            }
        } else if(rtMode==24){
            indirect=vec3(0.0);localDirect=vec3(0.0);
            return vec3(0.0);
        }
    }
    if(rayMode && rtMode==24){
        indirect=vec3(0.0);localDirect=vec3(0.0);
        return vec3(0.0);
    }
#endif
    vec3 diffuse=albedo*(1.0-metal);
    vec3 f0=mix(vec3(0.04),albedo,metal);
    vec3 h=normalize(sun+view+vec3(1e-5));
    float grazing=pow(1.0-clamp(dot(h,view),0.0,1.0),5.0);
    vec3 fresnel=mix(f0,vec3(1.0),grazing);
    float lobe=min(dielectricSpec(n,view,sun,rough)/(0.04+0.96*grazing),4.0);
    vec3 skyTint=mix(vec3(0.19,0.20,0.25),vec3(0.45,0.51,0.60),0.5+0.5*n.y);
    indirect=(diffuse*skyTint+f0*metal*0.08)*skyLight()*mix(1.0,0.43,refugeInterior(p))*absorption;
    localDirect=sampleLocalLightsWithSpec(p,n,view,diffuse,rough,false,deskPaper?0.0:1.0);
#ifdef PLUSD_SOFTWARE_RT
    indirect+=reflected;
#endif
    return indirect+(diffuse+fresnel*lobe*(deskPaper?0.0:1.0))*max(dot(n,sun),0.0)*direct*keyLight()+localDirect;
}
