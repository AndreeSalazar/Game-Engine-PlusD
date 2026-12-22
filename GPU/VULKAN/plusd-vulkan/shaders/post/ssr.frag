// Opaque PBR reflection preview. Uses the same perspective-correct finite
// screen ray as water, without modifying the established water path.
// Packed sceneLight.a: 1 + roughness5 + 32*metalness5; zero means absent.
vec2 ssrMaterial(float packed) {
    int code = int(round(packed))-1;
    return vec2(float(code & 31),float(code >> 5))/31.0;
}

float ssrEligibility(vec2 material) {
    // This first preview is restricted to polished metallic surfaces.
    return smoothstep(0.3,0.65,material.y)*(1.0-smoothstep(0.35,0.65,material.x));
}

float ssrHit(vec3 position, vec3 normal, vec2 material, float scale, ivec2 size,
             out ivec2 hit, out vec3 point) {
    vec3 viewDir=normalize(-position);
    if(ssrEligibility(material)<=0.0 || dot(viewDir,normal)<=0.0) return 0.0;
    vec3 reflectDir=reflect(-viewDir,normal);
    return waterReflectionHit(position+normal*0.04,reflectDir,scale,size,hit,point);
}
