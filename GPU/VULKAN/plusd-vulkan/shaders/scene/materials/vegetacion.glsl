// Shading for thin, two-sided surfaces. Position and relief are in metres.
vec3 shadeFoliage(vec3 point, vec3 geometricNormal, vec3 tint, vec3 view,
                  vec3 sun, float direct, out vec3 indirect, out vec3 localDirect) {
    vec3 n = dot(geometricNormal, view) < 0.0 ? -geometricNormal : geometricNormal;
    vec2 pattern = vec2(point.x + 0.73*point.z, point.y + 0.31*point.z);
    float fibres = groundNoise(pattern*vec2(42.0, 8.0));
    float pigment = groundNoise(pattern*3.4);
    vec3 shadingNormal = detailNormal(n, 0.0007*fibres, dFdx(point), dFdy(point));
    float ndl = dot(shadingNormal, sun);
    float rain = precipitation();

    vec3 albedo = tint * mix(0.72, 1.04, pigment) * mix(1.0, 0.80, rain);
    float front = max(ndl, 0.0);
    float back = max(-ndl, 0.0);
    float forwardScatter = pow(max(dot(-view, sun), 0.0), 3.0);
    vec3 transmission = albedo * vec3(0.82, 1.0, 0.38)
                       * back * (0.22 + 0.39*forwardScatter);
    vec3 ambient = mix(vec3(0.23, 0.21, 0.16), vec3(0.43, 0.50, 0.54), 0.5 + 0.5*n.y);

    float roughness = clamp(0.58 + 0.16*(fibres-0.5) - 0.14*rain, 0.40, 0.70);
    float sheen = min(dielectricSpec(shadingNormal, view, sun, roughness), 0.65);
    indirect=albedo*ambient*skyLight();
    localDirect=sampleLocalLights(point,shadingNormal,view,albedo,roughness, false);
    return indirect
         + direct*keyLight()*(front*(albedo + vec3(0.32*sheen)) + transmission)
         + localDirect;
}

// Palm trunks use scars across the stem instead of the grain of timber boards.
vec3 shadePalmBark(vec3 point, vec3 normal, vec3 tint, vec3 view, vec3 sun,
                   float direct, out vec3 indirect, out vec3 localDirect) {
    vec2 p = vec2(point.x*0.72+point.z*0.91,point.y);
    float warp=groundNoise(p*vec2(3.0,1.3));
    float rings=20.0*point.y+0.73*(warp-0.5);
    float phase=fract(rings);
    float scar=smoothstep(0.03,0.11,phase)*(1.0-smoothstep(0.19,0.35,phase));
    scar=mix(scar,0.18,smoothstep(0.22,1.1,fwidth(rings)));
    float fibre=groundNoise(p*vec2(23.0,3.4));
    vec3 n=detailNormal(normal,0.0025*scar+0.002*fibre,dFdx(point),dFdy(point));
    vec3 albedo=tint*(0.57+0.25*warp+0.18*fibre+0.36*scar);
    vec3 ambient=mix(vec3(0.22,0.20,0.16),vec3(0.49,0.54,0.59),0.5+0.5*n.y);
    indirect=albedo*ambient*skyLight();
    float light=max(dot(n,sun),0.0);
    float lobe=min(dielectricSpec(n,view,sun,0.89),0.25);
    localDirect=sampleLocalLights(point,n,view,albedo,0.89, false);
    return indirect+(albedo+vec3(lobe*0.15))*light*direct*keyLight()+localDirect;
}
