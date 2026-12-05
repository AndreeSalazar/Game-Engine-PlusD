CharacterShade shadeCharacter(CharacterMaterial material, CharacterLighting lighting,
                              vec3 normal, vec3 viewDirection,
                              float ribbonSide, vec3 screenRay) {
    if (material.model == CHARACTER_SKIN)
        return shadeCharacterSkin(material, lighting, normal, viewDirection);
    if (material.model == CHARACTER_CLOTH)
        return shadeCharacterCloth(material, lighting, normal, viewDirection);
    if (material.model == CHARACTER_EYE)
        return shadeCharacterEye(material, lighting, normal, viewDirection);
    return shadeCharacterHair(material, lighting, normal, viewDirection,
                              ribbonSide, screenRay);
}
