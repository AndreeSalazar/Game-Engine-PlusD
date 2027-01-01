#version 450
layout(binding=0) uniform sampler2D sceneHDR;
layout(binding=1) uniform sampler2D geometry;
layout(location=0) out uint rate;
bool valid(vec4 c,vec4 g){
    float n=dot(g.xyz,g.xyz);
    return c.a==438. && g.w>=8. && n>=.98 && n<=1.02 &&
        !any(isnan(c))&&!any(isinf(c))&&!any(isnan(g))&&!any(isinf(g))&&
        all(greaterThanEqual(c.rgb,vec3(0.)))&&all(lessThanEqual(c.rgb,vec3(1.5)));
}
bool consistent(ivec2 p,vec4 c,vec4 g){
    vec4 nc=texelFetch(sceneHDR,p,0),ng=texelFetch(geometry,p,0);
    return valid(nc,ng)&&dot(g.xyz,ng.xyz)>=.995&&abs(g.w-ng.w)<=max(.03,.015*min(g.w,ng.w))&&
       all(lessThanEqual(abs(c.rgb-nc.rgb),.025*max(vec3(1.),abs(c.rgb))));
}
void main(){
    ivec2 tile=ivec2(gl_FragCoord.xy),base=tile*16,size=textureSize(sceneHDR,0);
    rate=0u;
    // Full 16x16 tile plus one-pixel guard. Partial/screen border tiles
    // are native. No sampling history and no assumption that distance alone is safe.
    if(any(lessThan(base,ivec2(1)))||any(greaterThanEqual(base+ivec2(16),size)))return;
    ivec2 p=base+ivec2(8);
    vec4 c=texelFetch(sceneHDR,p,0),g=texelFetch(geometry,p,0);
    if(!valid(c,g))return;
    if(!consistent(base,c,g)||!consistent(base+ivec2(15,0),c,g)||
       !consistent(base+ivec2(0,15),c,g)||!consistent(base+ivec2(15),c,g))return;
    // Exhaustive per-tile guide check, not sparse corner-only sampling.
    for(int y=-1;y<=16;y++)for(int x=-1;x<=16;x++)
        if(!consistent(base+ivec2(x,y),c,g))return;
    rate=5u; // Vulkan fragment shading rate attachment encoding 2x2.
}
