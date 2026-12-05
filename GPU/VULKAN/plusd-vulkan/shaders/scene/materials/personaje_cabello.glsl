CharacterShade shadeCharacterHair(CharacterMaterial material, CharacterLighting lighting,
                                    vec3 normal, vec3 viewDirection,
                                    float ribbonSide, vec3 screenRay) {
    CharacterShade result;
    vec3 n = normalize(normal);
    vec3 v = normalize(viewDirection);
    vec3 l = normalize(lighting.keyDirection);
    float strandLight = abs(dot(n, l));
    float diffuse = 0.28 + 0.72 * strandLight;
    float backLight = max(-dot(n, l), 0.0)
                    * pow(max(dot(v, -l), 0.0), 2.0);
    vec3 hemisphere = characterHemisphere(n, lighting);
    vec3 strand = dFdx(screenRay) * dFdy(ribbonSide)
                - dFdy(screenRay) * dFdx(ribbonSide);
    float strandLength = length(strand);
    float anisotropicLobes = 0.0;
    if (strandLength > 1e-8) {
        vec3 tangent = strand / strandLength;
        vec3 halfDirection = normalize(v + l);
        float along = dot(tangent, halfDirection);
        float across = max(1.0 - along * along, 0.0);
        float footprint = clamp(fwidth(along), 0.0, 0.5);
        float exponent = mix(52.0, 14.0, material.roughness)
                      / (1.0 + 18.0 * footprint * footprint);
        float shifted = max(1.0 - pow(clamp(abs(along - 0.16 * material.anisotropy),0.0,1.0),2.0),0.0);
        anisotropicLobes = 0.62 * pow(across, exponent)
                         + 0.22 * pow(shifted, max(3.0, exponent * 0.32));
    }
    vec3 backScatter = material.fuzzColor * backLight * material.fuzzStrength;
    result.diffuse = material.diffuseColor * hemisphere
                   + material.diffuseColor * diffuse * lighting.keyRadiance
                     * lighting.keyVisibility
                   + backScatter * lighting.keyRadiance * lighting.keyVisibility;
    vec3 halfDirection = normalize(v + l);
    float viewHalf = max(dot(v, halfDirection), 0.0);
    vec3 fresnel = material.f0 + (1.0 - material.f0) * pow(1.0 - viewHalf, 5.0);
    result.specular = lighting.keyRadiance * fresnel
                    * anisotropicLobes * strandLight * lighting.keyVisibility;
    result.indirect = material.diffuseColor * hemisphere;
    result.skinSpecularMask = 0.0;
    return result;
}
