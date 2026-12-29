const int CHARACTER_SKIN = 0;
const int CHARACTER_CLOTH = 1;
const int CHARACTER_EYE = 2;
const int CHARACTER_HAIR = 3;
const float CHARACTER_PI = 3.14159265359;

// Portable inputs. A game maps its own textures/material records to these values;
// the shading functions do not read scene IDs, descriptors, or engine uniforms.
struct CharacterMaterial {
    int model;
    vec3 baseColor;
    vec3 diffuseColor;
    float roughness;
    float metalness;
    vec3 f0;
    vec3 wrap;
    vec3 subsurfaceColor;
    float subsurfaceStrength;
    vec3 fuzzColor;
    float fuzzStrength;
    float anisotropy;
};

struct CharacterLighting {
    vec3 keyDirection;
    vec3 keyRadiance;
    vec3 skyRadiance;
    vec3 groundRadiance;
    float keyVisibility;
};

struct CharacterShade {
    vec3 diffuse;
    vec3 specular;
    vec3 indirect;
    float skinSpecularMask;
};

CharacterMaterial characterMaterial(
    int model, vec3 baseColor, float roughness, vec3 f0, vec3 wrap,
    vec3 subsurfaceColor, float subsurfaceStrength, vec3 fuzzColor,
    float fuzzStrength, float anisotropy) {
    CharacterMaterial material;
    material.model = model;
    material.baseColor = max(baseColor, vec3(0.0));
    material.diffuseColor = material.baseColor;
    material.roughness = clamp(roughness, 0.04, 1.0);
    material.metalness = 0.0;
    material.f0 = clamp(f0, vec3(0.0), vec3(0.16));
    material.wrap = max(wrap, vec3(0.0));
    material.subsurfaceColor = max(subsurfaceColor, vec3(0.0));
    material.subsurfaceStrength = clamp(subsurfaceStrength, 0.0, 1.0);
    material.fuzzColor = max(fuzzColor, vec3(0.0));
    material.fuzzStrength = clamp(fuzzStrength, 0.0, 1.0);
    material.anisotropy = clamp(anisotropy, 0.0, 0.95);
    return material;
}

CharacterMaterial characterSkin(vec3 baseColor) {
    return characterMaterial(CHARACTER_SKIN, baseColor, 0.42, vec3(0.04),
        vec3(0.43, 0.24, 0.12), vec3(0.52, 0.18, 0.075), 0.22,
        vec3(0.0), 0.0, 0.0);
}

CharacterMaterial characterCloth(vec3 baseColor, float roughness, vec3 fuzzColor, float fuzzStrength) {
    return characterMaterial(CHARACTER_CLOTH, baseColor, roughness, vec3(0.04),
        vec3(0.0), vec3(0.0), 0.0, fuzzColor, fuzzStrength, 0.0);
}

CharacterMaterial characterEye(vec3 baseColor, float corneaRoughness) {
    return characterMaterial(CHARACTER_EYE, baseColor, corneaRoughness, vec3(0.04),
        vec3(0.0), vec3(0.0), 0.0, vec3(0.0), 0.0, 0.0);
}

CharacterMaterial characterHair(vec3 baseColor, float roughness, float anisotropy) {
    return characterMaterial(CHARACTER_HAIR, baseColor, roughness, vec3(0.06, 0.045, 0.035),
        vec3(0.0), vec3(0.0), 0.0, baseColor * 0.12, 0.08, anisotropy);
}

vec3 characterHemisphere(vec3 normal, CharacterLighting lighting) {
    return mix(lighting.groundRadiance, lighting.skyRadiance,
               clamp(0.5 + 0.5 * normal.y, 0.0, 1.0));
}

float characterSmithG1(float cosine, float alphaSquared) {
    float c = max(cosine, 1e-4);
    return 2.0 * c / (c + sqrt(alphaSquared + (1.0 - alphaSquared) * c * c));
}

vec3 characterGGX(vec3 normal, vec3 viewDirection, vec3 lightDirection,
                  float roughness, vec3 f0) {
    float nDotL = max(dot(normal, lightDirection), 0.0);
    float nDotV = dot(normal, viewDirection);
    if (nDotL <= 0.0 || nDotV <= 0.0 || length(viewDirection + lightDirection) <= 1e-4) return vec3(0.0);

    nDotV = max(nDotV, 1e-4);
    vec3 halfDirection = normalize(viewDirection + lightDirection);
    float nDotH = max(dot(normal, halfDirection), 0.0);
    float vDotH = max(dot(viewDirection, halfDirection), 0.0);
    float alpha = max(roughness * roughness, 0.0025);
    float alphaSquared = alpha * alpha;
    float denominator = nDotH * nDotH * (alphaSquared - 1.0) + 1.0;
    float distribution = alphaSquared / (CHARACTER_PI * denominator * denominator);
    float geometry = characterSmithG1(nDotV, alphaSquared)
                   * characterSmithG1(nDotL, alphaSquared);
    vec3 fresnel = f0 + (1.0 - f0) * pow(1.0 - vDotH, 5.0);
    return fresnel * (distribution * geometry * nDotL / max(4.0 * nDotV, 1e-4));
}

float characterSkinSpecularMask(vec3 normal, vec3 viewDirection,
                                vec3 lightDirection, float roughness) {
    float nDotL = max(dot(normal, lightDirection), 0.0);
    float nDotV = dot(normal, viewDirection);
    if (nDotL <= 0.0 || nDotV <= 0.0 || length(viewDirection + lightDirection) <= 1e-4) return 0.0;
    nDotV = max(nDotV, 1e-4);
    vec3 halfDirection = normalize(viewDirection + lightDirection);
    float nDotH = max(dot(normal, halfDirection), 0.0);
    float vDotH = max(dot(viewDirection, halfDirection), 0.0);
    float alpha = max(roughness * roughness, 0.0025);
    float alphaSquared = alpha * alpha;
    float denominator = nDotH * nDotH * (alphaSquared - 1.0) + 1.0;
    float distribution = alphaSquared / (CHARACTER_PI * denominator * denominator);
    float geometry = characterSmithG1(nDotV, alphaSquared)
                   * characterSmithG1(nDotL, alphaSquared);
    float fresnel = 0.04 + 0.96 * pow(1.0 - vDotH, 5.0);
    return distribution * geometry * nDotL * fresnel / max(4.0 * nDotV * 0.04, 1e-4);
}
