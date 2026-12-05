CharacterShade shadeCharacterCloth(CharacterMaterial material, CharacterLighting lighting,
                                    vec3 normal, vec3 viewDirection) {
    CharacterShade result;
    vec3 n = normalize(normal);
    vec3 v = normalize(viewDirection);
    vec3 l = normalize(lighting.keyDirection);
    float nDotL = max(dot(n, l), 0.0);
    float grazing = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0);
    vec3 hemisphere = characterHemisphere(n, lighting);
    vec3 fuzz = material.fuzzColor * material.fuzzStrength * grazing;
    result.diffuse = material.diffuseColor * hemisphere
                   + (material.diffuseColor * nDotL + fuzz * max(nDotL, 0.08))
                     * lighting.keyRadiance * lighting.keyVisibility;
    result.specular = lighting.keyRadiance
                    * characterGGX(n, v, l, material.roughness, material.f0)
                    * lighting.keyVisibility;
    result.indirect = material.diffuseColor * hemisphere;
    result.skinSpecularMask = 0.0;
    return result;
}
