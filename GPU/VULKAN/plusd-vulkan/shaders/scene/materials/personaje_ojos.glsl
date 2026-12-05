CharacterShade shadeCharacterEye(CharacterMaterial material, CharacterLighting lighting,
                                  vec3 normal, vec3 viewDirection) {
    CharacterShade result;
    vec3 n = normalize(normal);
    vec3 v = normalize(viewDirection);
    vec3 l = normalize(lighting.keyDirection);
    float nDotL = max(dot(n, l), 0.0);
    vec3 hemisphere = characterHemisphere(n, lighting);
    vec3 cornea = characterGGX(n, v, l, material.roughness, material.f0);
    vec3 tightGlint = characterGGX(n, v, l,
                                   max(0.035, material.roughness * 0.42), material.f0);
    result.diffuse = material.diffuseColor * hemisphere
                   + material.diffuseColor * nDotL * lighting.keyRadiance
                     * lighting.keyVisibility;
    result.specular = lighting.keyRadiance * lighting.keyVisibility
                    * (cornea + 0.18 * tightGlint);
    result.indirect = material.diffuseColor * hemisphere;
    result.skinSpecularMask = 0.0;
    return result;
}
