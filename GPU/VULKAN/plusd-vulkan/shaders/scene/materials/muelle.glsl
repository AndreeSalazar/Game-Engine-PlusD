layout(binding=3) uniform sampler2D pierColor;
layout(binding=4) uniform sampler2D pierSurface;

// World-aligned mapping for the axis-aligned boards of the Paseo pier.
// This material consumes the existing position/normal contract of ASH1.
vec3 shadePier(vec3 point, vec3 normal, vec3 baseTint, vec3 view, vec3 sun,
                float direct, out vec3 indirect, out vec3 localDirect) {
    vec3 axis = abs(normal);
    vec3 across = axis.x > axis.y && axis.x > axis.z ? vec3(0,1,0) : vec3(1,0,0);
    vec3 along = axis.z > max(axis.x,axis.y) ? vec3(0,1,0) : vec3(0,0,1);
    vec2 uv = vec2(dot(point,across)/1.25,dot(point,along)/3.6);
    vec3 albedo = texture(pierColor,uv).rgb * clamp(baseTint.r/0.27,0.65,1.35);
    vec4 packed = texture(pierSurface,uv);
    vec2 slopes = packed.rg * 2.0 - 1.0;
    vec3 bent = normalize(normal + 1.35*(slopes.x*across + slopes.y*along));

    float wet = precipitation() * smoothstep(0.25,0.85,normal.y);
    float roughness = mix(clamp(packed.a,0.35,0.95),0.30,wet);
    albedo *= mix(1.0,0.62,wet);
    vec3 ambient = mix(vec3(0.23,0.19,0.15),vec3(0.47,0.55,0.66),0.5+0.5*bent.y);
    float light = max(dot(sun,bent),0.0);
    float specular = dielectricSpec(bent,view,sun,roughness);
    indirect=albedo*ambient*skyLight()*packed.b;
    // Diffuse fill from the water plane is strongest on the underside nearby.
    float height = point.y-clock_data.waterLevel;
    if (height>=0.0 && height<8.0) {
        float lowerHemisphere = clamp(0.28-0.72*bent.y,0.0,1.0);
        vec3 waterTint = vec3(0.10,0.29,0.25);
        indirect += albedo*skyLight()*waterTint*packed.b*lowerHemisphere*exp(-0.42*height);
    }
    localDirect = sampleLocalLights(point, bent, view, albedo, roughness, false);
    return indirect
         +(albedo+vec3(specular))*light*direct*keyLight()
         + localDirect;
}
