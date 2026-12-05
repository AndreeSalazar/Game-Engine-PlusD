CharacterShade shadeCharacterSkin(CharacterMaterial material, CharacterLighting lighting,
                                   vec3 normal, vec3 viewDirection) {
    CharacterShade result;
    vec3 n = normalize(normal);
    vec3 v = normalize(viewDirection);
    vec3 l = normalize(lighting.keyDirection);
    float nDotL = dot(n, l);
    vec3 wrap = clamp((vec3(nDotL) + material.wrap) / (1.0 + material.wrap),
                      vec3(0.0), vec3(1.0));
    float backLight = max(-nDotL, 0.0);
    float backView = pow(max(dot(-v, -l), 0.0), 3.0);
    vec3 scatter = material.diffuseColor * material.subsurfaceColor
                 * backLight * (0.12 + 0.28 * backView)
                 * material.subsurfaceStrength * lighting.keyVisibility;
    vec3 hemisphere = characterHemisphere(n, lighting);
    result.diffuse = material.diffuseColor * hemisphere
                   + material.diffuseColor * wrap * lighting.keyRadiance
                     * lighting.keyVisibility
                   + scatter * lighting.keyRadiance;
    result.specular = lighting.keyRadiance
                    * characterGGX(n, v, l, material.roughness, material.f0)
                    * lighting.keyVisibility;
    result.indirect = material.diffuseColor * hemisphere;
    result.skinSpecularMask = characterSkinSpecularMask(
        n, v, l, material.roughness) * lighting.keyVisibility;
    return result;
}
