// The opaque pass and rain composition sample the same advected field.
float hash(vec2 p) {
    vec3 h = fract(p.xyx * 0.1031);
    h += dot(h, h.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}
float noise2(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f*f*(3.0-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),
               mix(hash(i+vec2(0,1)),hash(i+1.0),f.x),f.y);
}
float weatherField(vec2 p) {
    return 0.70*noise2(p)+0.30*noise2(p*2.3+vec2(4.1,8.2));
}
