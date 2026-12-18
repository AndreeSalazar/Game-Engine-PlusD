// Nieves replaces the four ground/pier image slots only in its own scene.
vec3 shadeWinterSurface(vec3 point, vec3 n, vec3 view, vec3 sun, float direct,
                        float compacted, out vec3 indirect, out vec3 localDirect) {
    vec2 snowUV=point.xz/3.0;
    vec2 rockUV=point.xz/4.0;
    vec4 snow=texture(groundSurface,snowUV);
    vec4 rock=texture(pierSurface,rockUV);
    float patchNoise=groundNoise(point.xz*0.52)-0.5;
    float exposed=smoothstep(0.12,0.40,1.0-n.y+patchNoise*0.11);
    float stone=max(exposed,compacted*0.65);
    vec3 icy=texture(groundColor,snowUV).rgb*mix(1.0,0.81,compacted);
    vec3 albedo=mix(icy,texture(pierColor,rockUV).rgb,stone);

    vec3 axis=abs(n.x)<0.98?vec3(1,0,0):vec3(0,0,1);
    vec3 T=normalize(axis-n*dot(axis,n));
    vec3 B=normalize(cross(T,n));
    vec2 tilt=mix(snow.rg,rock.rg,stone)*2.0-1.0;
    // The normal mips lose amplitude naturally; fade high frequencies at long range.
    float nearDetail=1.0-smoothstep(23.0,112.0,length(clock_data.eye.xyz-point));
    tilt*=mix(0.63,1.0,stone)*nearDetail;
    vec3 bent=normalize(n*sqrt(max(0.025,1.0-dot(tilt,tilt)))+T*tilt.x+B*tilt.y);

    float ao=mix(snow.b,rock.b,stone);
    float roughness=clamp(mix(mix(snow.a,0.68,compacted),rock.a,stone),0.45,0.96);
    vec3 skyTint=mix(vec3(0.24,0.30,0.40),vec3(0.58,0.67,0.80),0.5+0.5*n.y);
    indirect=albedo*skyTint*skyLight()*ao;
    float ndotl=max(dot(bent,sun),0.0);
    float spec=min(dielectricSpec(bent,view,sun,roughness),0.6);
    localDirect=sampleLocalLights(point,bent,view,albedo,roughness,false);
    return indirect+(albedo+vec3(spec))*ndotl*direct*keyLight()+localDirect;
}
