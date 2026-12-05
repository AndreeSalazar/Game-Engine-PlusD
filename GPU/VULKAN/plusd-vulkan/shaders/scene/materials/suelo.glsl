// World-scale materials for soil, short grass and exposed stone.
vec3 shadeGround(vec3 point, vec3 normal, vec3 view, vec3 sun, float direct,
                 vec2 lightingScale, out vec3 indirect, out vec3 localDirect) {
    mat2 rotation = mat2(0.8,-0.6,0.6,0.8);
    vec2 metres = rotation*point.xz;
    vec2 field = metres*0.36;
    vec2 warp = vec2(groundNoise(field+vec2(3.1,8.7)),groundNoise(field+vec2(15.7,2.3)))-0.5;
    float land = groundNoise(metres*0.12+2.1);
    float clumps = groundNoise(metres*2.7+warp);
    float grains = groundNoise(metres*29.0);
    float grass = smoothstep(0.37,0.67,0.56*land+0.32*groundNoise(field+warp*1.7)+0.12*clumps);
    float rock = smoothstep(0.12,0.53,1.0-normal.y+0.17*(clumps-0.5));

    vec2 uv = metres/1.9;
    vec2 secondUv = rotation*uv*0.68+vec2(0.31,0.53);
    vec4 soilA = texture(groundSurface,uv);
    vec4 soilB = texture(groundSurface,secondUv);
    vec3 mineral = mix(texture(groundColor,uv).rgb,texture(groundColor,secondUv).rgb,land);
    vec2 relief = mix(soilA.rg*2.0-1.0,transpose(rotation)*(soilB.rg*2.0-1.0)*0.68,land);

    vec3 earth = mix(vec3(0.142,0.086,0.047),vec3(0.35,0.25,0.15),clumps);
    earth = mix(earth,mineral*vec3(0.93,0.83,0.70),0.56);
    vec3 turf = mix(vec3(0.035,0.080,0.020),vec3(0.145,0.210,0.062),clumps);
    turf *= 0.82+0.34*grains;
    vec3 stone = mix(mineral*0.74,vec3(0.29,0.295,0.266),0.58+0.18*grains);
    vec3 albedo = mix(mix(earth,turf,grass),stone,rock);

    // Project packed planar slopes onto the tangent plane and add metre-scale relief.
    float height = mix(0.028,0.013,grass)*clumps+0.0035*grains;
    vec3 bent = detailNormal(normal,height,dFdx(point),dFdy(point));
    vec2 oriented = transpose(rotation)*relief;
    vec3 slope = vec3(oriented.x,0.0,oriented.y);
    slope -= normal*dot(slope,normal);
    bent = normalize(bent+slope*mix(0.24,0.72,max(rock,1.0-grass)));

    float wet = precipitation()*smoothstep(0.50,0.98,normal.y);
    float mineralRoughness = clamp(mix(soilA.a,soilB.a,land),0.49,0.94);
    float roughness = mix(mix(mineralRoughness,0.91,grass*(1.0-rock)),0.36,wet);
    albedo *= mix(1.0,0.62,wet);
    vec3 ambient = mix(vec3(0.17,0.19,0.15),vec3(0.37,0.43,0.48),0.5+0.5*bent.y);
    float cavity = mix(0.78+0.20*clumps,mix(soilA.b,soilB.b,land),0.55*(1.0-grass));
    indirect = albedo*ambient*skyLight()*cavity*lightingScale.x;
    float diffuse = max(dot(bent,sun),0.0);
    float specular = min(dielectricSpec(bent,view,sun,roughness),0.7)*mix(0.75,0.18,grass);
    localDirect = sampleLocalLights(point, bent, view, albedo, roughness, false);
    return indirect+(albedo+vec3(specular))*diffuse*keyLight()*direct*lightingScale.y
         + localDirect;
}
