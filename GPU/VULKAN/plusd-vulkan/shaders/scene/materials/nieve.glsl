// Nieves replaces the four ground/pier image slots only in its own scene.
vec3 shadeWinterSurface(vec3 point, vec3 n, vec3 view, vec3 sun, float direct,
                        float compacted, bool polished, out vec3 indirect, out vec3 localDirect) {
    vec2 snowUV=point.xz/3.0;
    vec2 rockUV=point.xz/4.0;
    vec4 snow=texture(groundSurface,snowUV);
    vec4 rock=texture(pierSurface,rockUV);
    float patchNoise=groundNoise(point.xz*0.52)-0.5;
    float exposed=smoothstep(0.12,0.40,1.0-n.y+patchNoise*0.11);
    float stone=max(exposed,compacted*0.65);
    vec3 icy=texture(groundColor,snowUV).rgb*mix(1.0,0.81,compacted);
    vec3 rockAlbedo=texture(pierColor,rockUV).rgb;
    vec2 contacts=vec2(0);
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
        float displaced=marks.rut*mix(0.79,1.0,edge);
        icy=mix(icy,icy*vec3(0.50,0.61,0.73),0.70*displaced);
        icy+=vec3(0.23,0.25,0.27)*marks.rim*(0.60+0.40*edge);
        stone=exposed*(1.0-0.72*contacts.y);
        vec4 front=probeData.winterWeather;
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
                vec2 flow=vec2(dot(point.xz,direction)-winterWindTravel(front.w),dot(point.xz,crossWind));
                float wake=smoothstep(0.52,0.86,groundNoise(flow*vec2(0.38,1.65)));
                float loose=(1.0-compacted*0.61)*smoothstep(0.70,0.97,n.y);
                icy+=vec3(0.14,0.17,0.20)*wake*front.x*loose*(0.32+0.68*winterWindGust(front.w));
            }
            wet=front.z*(0.30+0.70*compacted)*(1.0-0.64*fresh);
            icy*=1.0-0.17*wet;
            rockAlbedo*=1.0-0.21*wet;
        }
    }
    vec3 albedo=mix(icy,rockAlbedo,stone);

    vec3 axis=abs(n.x)<0.98?vec3(1,0,0):vec3(0,0,1);
    vec3 T=normalize(axis-n*dot(axis,n));
    vec3 B=normalize(cross(T,n));
    vec2 tilt=mix(snow.rg,rock.rg,stone)*2.0-1.0;
    // The normal mips lose amplitude naturally; fade high frequencies at long range.
    float nearDetail=1.0-smoothstep(23.0,112.0,length(clock_data.eye.xyz-point));
    tilt*=mix(0.63,1.0,stone)*nearDetail;
    vec3 bent=normalize(n*sqrt(max(0.025,1.0-dot(tilt,tilt)))+T*tilt.x+B*tilt.y
        -vec3(debrisSlope.x,0.0,debrisSlope.y));

    float ao=mix(snow.b,rock.b,stone);
    float roughness=clamp(mix(mix(snow.a,0.68,compacted),rock.a,stone)-wet*0.20,0.35,0.96);
    vec3 skyTint=mix(vec3(0.24,0.30,0.40),vec3(0.58,0.67,0.80),0.5+0.5*n.y);
    indirect=albedo*skyTint*skyLight()*ao*(1.0-contacts.x)*(1.0-0.13*print)*(1.0-0.54*debrisContact);
    float ndotl=max(dot(bent,sun),0.0);
    float spec=min(dielectricSpec(bent,view,sun,roughness),0.6);
    localDirect=sampleLocalLights(point,polished?normalize(mix(n,bent,0.35)):bent,
                                 view,albedo,roughness,false);
    return indirect+(albedo+vec3(spec))*ndotl*direct*keyLight()*(1.0-0.23*debrisContact)+localDirect;
}
