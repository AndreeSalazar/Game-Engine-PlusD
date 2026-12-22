// Shared color/shadow addressing for the 8x8 prop atlas.
const int PROP_MASK_CODE = 1152;
float propWrap(float v,int mode) {
    if(mode==1) return clamp(v,0.0,1.0);
    if(mode==2) return 1.0-abs(mod(v,2.0)-1.0);
    return fract(v);
}
bool propMasked(vec3 uv) { return int(round(uv.z)) >= PROP_MASK_CODE; }
vec2 propAtlasUV(vec3 uv,out float scale,out int wrap) {
    int code=int(round(uv.z)) % PROP_MASK_CODE;
    int slot=code % 64;
    wrap=(code / 64) % 9;
    vec2 edge=vec2(float(slot % 8),float(slot / 8))*0.125;
    scale=(code>=576?480.0:224.0)/2048.0;
    return edge+16.0/2048.0+scale*vec2(propWrap(uv.x,wrap % 3),propWrap(uv.y,wrap / 3));
}
bool propMaskReject(vec4 base,vec3 uv) {
    return propMasked(uv) && base.a < 128.0/255.0;
}
