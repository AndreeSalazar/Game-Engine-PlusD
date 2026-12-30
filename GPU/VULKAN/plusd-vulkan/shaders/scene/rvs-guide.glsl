// Packed guide producer for static, audited authored material 438.
// No global expanded guide and no half-float conversion of integer IDs.
uvec4 rvsPackGuide(vec3 normal,float depth,vec3 diffuse,uint face,bool protect){
    if(face==0u||face>0x7fffffffu||depth<=0.||isnan(depth)||isinf(depth)) return uvec4(0);
    vec3 n=normalize(normal);
    if(any(isnan(n))||any(isinf(n))||any(isnan(diffuse))||any(isinf(diffuse))) return uvec4(0);
    vec2 oct=n.xy/(abs(n.x)+abs(n.y)+abs(n.z));
    if(n.z<0.) oct=(1.-abs(oct.yx))*vec2(oct.x>=0.?1.:-1.,oct.y>=0.?1.:-1.);
    uvec3 color=uvec3(round(clamp(diffuse,0.,1.)*1023.));
    return uvec4(floatBitsToUint(depth),packSnorm2x16(oct),color.x|(color.y<<10u)|(color.z<<20u),face|(protect?0x80000000u:0u));
}
