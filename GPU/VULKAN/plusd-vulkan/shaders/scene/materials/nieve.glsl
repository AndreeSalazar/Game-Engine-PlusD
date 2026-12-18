// Filtered noise and analytic slope, so unresolved powder cannot glitter in motion.
vec3 snowPowderNoise(vec2 p,vec2 frequency,float footprint){
    vec2 i=floor(p),t=fract(p),f=t*t*(3.0-2.0*t);
    vec2 g=6.0*t*(1.0-t);
    float a=hash(i),b=hash(i+vec2(1,0)),c=hash(i+vec2(0,1)),d=hash(i+1.0);
    float ab=mix(a,b,f.x),cd=mix(c,d,f.x);
    float weight=1.0-smoothstep(0.3,1.0,footprint*max(frequency.x,frequency.y));
    return weight*vec3(mix(ab,cd,f.y)-0.5,
                       vec2(mix(b-a,d-c,f.y)*g.x,(cd-ab)*g.y)*frequency);
}

#include "snow-finish.glsl"

// Nieves replaces the four ground/pier image slots only in its own scene.
vec3 shadeWinterSurface(vec3 point, vec3 n, vec3 view, vec3 sun, float direct,
                        float compacted, vec2 catchment, float moundDepth,
                        bool polished, out vec3 indirect, out vec3 localDirect, out vec3 coverage) {
    vec2 snowUV=point.xz/3.0;
    vec2 rockUV=point.xz/4.0;
    vec4 snow=texture(groundSurface,snowUV);
    vec4 rock=texture(pierSurface,rockUV);
    float patchNoise=groundNoise(point.xz*0.52)-0.5;
    float pathMask=compacted;
    float exposed=smoothstep(0.12,0.40,1.0-n.y+patchNoise*0.11);
    float stone=max(exposed,compacted*0.65);
    vec3 icy=texture(groundColor,snowUV).rgb*mix(1.0,0.81,compacted);
    vec3 rockAlbedo=texture(pierColor,rockUV).rgb;
    vec4 contacts=vec4(0);
    float driftRelief=0.0;
    float powder=0.0;
    float scour=0.0;
    float windScour=0.0;
    float print=0.0;
    float debrisContact=0.0;
    vec2 debrisSlope=vec2(0.0);
    float wet=0.0;
    if(polished){
        float broad=groundNoise(point.xz*0.073);
        float breakup=groundNoise(point.xz*0.27+vec2(7,-4));
        float edge=groundNoise(point.xz*1.45);
        compacted=smoothstep(0.18,0.84,compacted+(edge-0.5)*0.22);
        exposed=smoothstep(0.10,0.46,1.0-n.y+(broad-0.42)*0.26);
        contacts=winterContacts(point);
        SnowMarks marks=winterMarks(point,false);
        print=marks.boot;
        debrisContact=marks.contact;
        debrisSlope=marks.slope;
        // Side projections prevent the steep banks from stretching a top-down texture.
        vec2 sideUV=(abs(n.x)>abs(n.z)?point.zy:point.xy)/4.0;
        vec2 sideDx=dFdx(sideUV),sideDy=dFdy(sideUV);
        float side=smoothstep(0.24,0.65,1.0-n.y);
        if(side>0.0){
            rockAlbedo=mix(rockAlbedo,textureGrad(pierColor,sideUV,sideDx,sideDy).rgb,side);
        }
        vec2 rotated=mat2(0.80,0.60,-0.60,0.80)*point.xz/8.7+vec2(0.34,0.57);
        vec3 broadSnow=texture(groundColor,rotated).rgb;
        icy=mix(icy,broadSnow,0.48)*mix(0.88,1.11,0.52*broad+0.48*breakup);
        vec3 packed=icy*vec3(0.57,0.66,0.73)*mix(0.88,1.08,edge);
        icy=mix(icy,packed,0.78*compacted+0.22*print*(1.0-compacted));
        icy*=1.0-0.27*print;
        // Thin bright powder is thrown ahead of a soft toe, not around a hard heel.
        icy=mix(icy,broadSnow*1.10,0.47*marks.bootRim);
        if(abs(material_uv.z-27.0)<0.25 && probeData.winterContactLook.z>0.5) {
            icy*=1.0-0.56*marks.tread;
        }
        float displaced=marks.rut*mix(0.79,1.0,edge);
        icy=mix(icy,icy*vec3(0.50,0.61,0.73),0.70*displaced);
        icy+=vec3(0.23,0.25,0.27)*marks.rim*(0.60+0.40*edge);
        stone=exposed*(1.0-0.72*contacts.y);
        if(probeData.winterContactLook.x>0.5){
            // Exposed cores are cold, compact and a little dirty. Powder piles up
            // on the lee side. Both masks are spatial; they do not follow the eye.
            float grain=groundNoise(point.xz*5.6+vec2(13.2,-8.1));
            float loose=1.0-0.76*compacted;
            powder=clamp(contacts.z*(0.92+0.50*edge)*loose
                         +0.35*marks.rim*loose,0.0,1.0);
            scour=clamp(contacts.w*(0.97+0.60*grain)
                        +0.34*debrisContact,0.0,1.0);
            float scuffed=smoothstep(0.35,0.79,pathMask+(edge-0.5)*0.12);
            float trailRim=smoothstep(0.16,0.38,pathMask)*(1.0-smoothstep(0.44,0.66,pathMask));
            float worn=0.62*scuffed*(0.62+0.38*breakup);
            vec3 crust=icy*vec3(0.58,0.71,0.87);
            icy=mix(icy,crust,worn);
            icy=mix(icy,mix(icy*1.17,broadSnow*1.25,0.5),powder*0.93);
            icy+=vec3(0.075,0.090,0.11)*trailRim*(0.44+0.56*edge);
            icy=mix(icy,icy*vec3(0.44,0.52,0.64),scour*0.79);
            stone=mix(stone,max(stone,0.31*scour*(0.6+0.4*grain)),1.0-powder);
            // A visual normal from a continuous surface profile, not deformation.
            driftRelief=(0.077*powder-0.026*scour+0.025*trailRim)*(0.74+0.26*edge);
        }
        vec4 front=probeData.winterWeather;
        // Broad world-locked spines are irregular and aligned to the dominant wind.
        // Geometry coverage and collision remain untouched, including deep-snow relief.
        float bank=0.0, stripped=0.0;
        if(catchment.x+catchment.y>0.0001) {
            vec2 axis=winterWindAxis(), across=vec2(-axis.y,axis.x);
            vec2 q=vec2(dot(point.xz,axis),dot(point.xz,across));
            float crest=groundNoise(q*vec2(0.13,0.47)+0.88*breakup);
            float outside=1.0-0.72*contacts.y;
            float dose=0.27+0.73*smoothstep(0.0,26.0,front.y);
            bank=smoothstep(0.07,0.73,catchment.x)*dose
                *smoothstep(0.24,0.79,crest+0.22*breakup)*outside;
            float seams=smoothstep(0.27,0.68,0.31*edge+0.69*crest);
            stripped=smoothstep(0.08,0.69,catchment.y)*(0.57+0.43*seams)
                *(1.0-0.62*bank);
            driftRelief+=0.23*bank-0.07*stripped;
        }
        if(front.y>0.0 || front.z>0.0){
            // The layer is world-locked and builds up on flat ground, lee
            // patches and around props; steep/exposed rock sheds fresh snow.
            float retention=(0.31+0.50*smoothstep(0.58,0.95,n.y))
                           *(0.72+0.66*broad)+0.27*contacts.y;
            float fresh=smoothstep(0.8,13.0,front.y*retention);
            stone*=1.0-fresh;
            icy=mix(icy,mix(icy,broadSnow,0.62)*1.10,fresh*0.78);
            print*=1.0-fresh*0.8;
            // Fresh powder softens old grooves; resting contact remains readable.
            debrisSlope*=1.0-fresh*0.48;
            if(front.x>0.0){
                vec2 direction=winterWindAxis();
                vec2 crossWind=vec2(-direction.y,direction.x);
                vec2 flow=vec2(dot(point.xz,direction)-probeData.winterContactLook.w,dot(point.xz,crossWind));
                float wake=smoothstep(0.52,0.86,groundNoise(flow*vec2(0.38,1.65)));
                float loose=(1.0-compacted*0.61)*smoothstep(0.70,0.97,n.y);
                icy+=vec3(0.14,0.17,0.20)*wake*front.x*loose*(0.32+0.68*winterWindGust(front.w));
            }
            wet=front.z*(0.30+0.70*compacted)*(1.0-0.64*fresh);
            icy*=1.0-0.17*wet;
            rockAlbedo*=1.0-0.21*wet;
        }
        vec2 brokenRockUV=mat2(0.80,0.60,-0.60,0.80)*point.xz/7.0+0.23*point.y;
        vec2 rockDx=dFdx(brokenRockUV),rockDy=dFdy(brokenRockUV);
        if(catchment.x+catchment.y>0.0001) {
            if(stripped>0.016) {
                // Prevent the high-contrast exposed rock from repeating the same tile.
                vec3 brokenRock=textureGrad(pierColor,brokenRockUV,rockDx,rockDy).rgb;
                rockAlbedo=mix(rockAlbedo,brokenRock,0.74*stripped);
            }
            stone=clamp(stone+0.89*stripped*(1.0-0.72*print),0.0,1.0);
            stone*=1.0-min(0.97,1.34*bank);
            icy=mix(icy,mix(icy,broadSnow,0.53)*vec3(1.22,1.25,1.27),0.90*bank);
            icy=mix(icy,icy*vec3(0.66,0.75,0.84),0.55*stripped);
            powder=max(powder,bank*0.82);
            scour=max(scour,0.62*stripped);
            windScour=stripped;
            wet*=1.0-0.46*bank;
        }
    }
    // Share the ground colour and material at the foot; only the thick part
    // trades the crust normal and narrow reflection for loose grains.
    float looseBank=smoothstep(0.012,0.19,moundDepth);
    vec2 grainSlope=vec2(0.0);
    float pixel=max(length(dFdx(point.xz)),length(dFdy(point.xz)));
    if(looseBank>0.0) {
        vec2 wind=winterWindAxis(), crossWind=vec2(-wind.y,wind.x);
        vec2 q=vec2(dot(point.xz,wind),dot(point.xz,crossWind));
        vec2 clumpFreq=vec2(2.6,4.4), ribFreq=vec2(8.5,15.0), grainFreq=vec2(36.0,49.0);
        vec3 clump=snowPowderNoise(q*clumpFreq+vec2(6.1,-3.4),clumpFreq,pixel);
        vec3 rib=snowPowderNoise(q*ribFreq,ribFreq,pixel);
        vec3 grain=snowPowderNoise(q*grainFreq+vec2(1.7,4.5),grainFreq,pixel);
        vec2 g=clump.yz*0.0160+rib.yz*0.0070+grain.yz*0.0021;
        grainSlope=wind*g.x+crossWind*g.y;
        icy*=1.0+looseBank*(0.12*clump.x+0.15*rib.x+0.08*grain.x);
        stone*=1.0-0.9*looseBank;
    }
    bool refugeLight=probeData.winterSkyCamera[1].w>0.5;
    // Coherent directional relief along the wind. It uses the actual key
    // direction for shading; no separate fake sun or change to the shadow map.
    if(refugeLight) {
        vec2 wind=winterWindAxis(),side=vec2(-wind.y,wind.x);
        vec2 q=vec2(dot(point.xz,wind),dot(point.xz,side));
        vec2 freq=vec2(2.3,5.8);
        vec3 ribs=snowPowderNoise(q*freq+vec2(19.2,-4.7),freq,pixel);
        float relief=(1.0-stone)*(1.0-0.60*compacted)*(1.0-smoothstep(6.0,17.0,length(ray)));
        grainSlope+=vec2(wind*ribs.y+side*ribs.z)*0.034*relief;
        icy*=1.0+ribs.x*0.11*relief;
    }
    // Keep the passage legible in flat weather using the existing trail/catchment,
    // not a painted line. Fresh snowfall and deep lee drifts naturally hide it.
    float pathWear=0.0;
    if(probeData.serviceLights[0].w>0.5){
        float dust=smoothstep(0.0,22.0,probeData.winterWeather.y);
        pathWear=smoothstep(0.22,0.81,compacted)*(1.0-0.66*dust)*(1.0-looseBank);
        icy*=mix(vec3(1),vec3(0.77,0.84,0.91),pathWear);
    }
    vec4 art=vec4(1.0,0.0,0.0,0.0);
    if(polished && mod(probeData.winterMoonClock.w,8.0)>=4.0
       && dot(probeData.refugeDoor.zw,probeData.refugeDoor.zw)>0.5){
        art=snowArtCoverage(point,n,compacted,pathMask,powder,moundDepth,wet,patchNoise);
        float coat=1.0-0.73*stone;
        // Powder reads by volume, crust by a silvery grain, melt by lost diffuse reflectance.
        vec3 snowBody=icy*vec3(1.12,1.13,1.18);
        vec3 crustBody=icy*vec3(0.81,0.94,1.07)*(1.0+0.16*patchNoise);
        vec3 meltBody=icy*vec3(0.53,0.65,0.71);
        icy=mix(icy,art.x*snowBody+art.y*crustBody+art.z*meltBody,art.w*coat);
    }
    coverage=art.xyz;
    vec3 albedo=mix(icy,rockAlbedo,stone);

    vec3 axis=abs(n.x)<0.98?vec3(1,0,0):vec3(0,0,1);
    vec3 T=normalize(axis-n*dot(axis,n));
    vec3 B=normalize(cross(T,n));
    vec2 tilt=mix(snow.rg,rock.rg,stone)*2.0-1.0;
    // The normal mips lose amplitude naturally; fade high frequencies at long range.
    float nearDetail=1.0-smoothstep(23.0,112.0,length(clock_data.eye.xyz-point));
    tilt*=mix(0.63,1.0,stone)*nearDetail*(1.0-0.40*windScour)*(1.0-0.66*looseBank);
    tilt*=1.0-art.w*(0.27*art.x+0.43*art.z);
    vec3 bent=normalize(n*sqrt(max(0.025,1.0-dot(tilt,tilt)))+T*tilt.x+B*tilt.y
        -vec3(debrisSlope.x+grainSlope.x*(refugeLight?1.0:looseBank),0.0,debrisSlope.y+grainSlope.y*(refugeLight?1.0:looseBank)));

    if(polished && probeData.winterContactLook.x>0.5) {
        vec3 shaped=detailNormal(bent,driftRelief,dFdx(point),dFdy(point));
        bent=normalize(mix(bent,shaped,0.63*nearDetail));
    }
    float ao=mix(snow.b,rock.b,stone);
    float roughness=clamp(mix(mix(snow.a,0.68,compacted),rock.a,stone)-wet*0.20,0.35,0.96);
    roughness=mix(clamp(roughness+0.16*powder-0.12*scour,0.32,0.99),0.985,looseBank);
    roughness=mix(roughness,0.56,pathWear*0.44);
    roughness=mix(roughness,dot(art.xyz,vec3(0.94,0.67,0.41)),art.w*(1.0-0.73*stone));
    vec3 skyTint=mix(vec3(0.24,0.30,0.40),vec3(0.58,0.67,0.80),0.5+0.5*n.y);
    indirect=albedo*skyTint*skyLight()*ao*(1.0-contacts.x)*(1.0-0.13*print)*(1.0-0.54*debrisContact)*(1.0-0.22*scour);
    float ndotl=max(dot(bent,sun),0.0);
    float spec=min(dielectricSpec(bent,view,sun,roughness),0.6)*(1.0-0.80*looseBank);
    localDirect=sampleLocalLights(point,polished?normalize(mix(n,bent,0.35)):bent,
                                 view,albedo,roughness,false);
    return indirect+(albedo+vec3(spec))*ndotl*direct*keyLight()*(1.0-0.23*debrisContact)+localDirect;
}
