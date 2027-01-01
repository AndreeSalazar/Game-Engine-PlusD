#version 450
layout(binding=0) uniform sampler2D sourceColor;
layout(binding=1) uniform sampler2D sourceGeometry;
layout(location=0) in vec2 uv;
layout(location=0) out vec4 target;

bool compatible(vec4 a,vec4 b){
    if(any(isnan(a))||any(isnan(b))||any(isinf(a))||any(isinf(b)))return false;
    if(a.w<=0.||b.w<=0.)return a.w<=0.&&b.w<=0.;
    float an=dot(a.xyz,a.xyz),bn=dot(b.xyz,b.xyz);
    return an>=.98&&an<=1.02&&bn>=.98&&bn<=1.02&&
           abs(a.w-b.w)<=max(.025,.01*min(a.w,b.w))&&dot(a.xyz,b.xyz)>=.97;
}
void main(){
    ivec2 size=textureSize(sourceColor,0);
    vec2 p=uv*vec2(size)-.5;
    ivec2 lo=ivec2(floor(p)), nearest=clamp(ivec2(floor(p+.5)),ivec2(0),size-1);
    vec2 f=fract(p);
    vec4 refGuide=texelFetch(sourceGeometry,nearest,0);
    vec3 refColor=texelFetch(sourceColor,nearest,0).rgb;
    vec3 color=vec3(0.);float total=0.;
    // Spatial, current-frame depth/normal guided reconstruction. Missing
    // high-resolution samples are not recovered exactly; nearest is safe
    // only as a low-resolution edge-preserving fallback.
    for(int y=0;y<2;y++)for(int x=0;x<2;x++){
        ivec2 at=clamp(lo+ivec2(x,y),ivec2(0),size-1);
        float w=(x==0?1.-f.x:f.x)*(y==0?1.-f.y:f.y);
        if(w==0.)continue;
        if(!all(equal(at,nearest))&&!compatible(refGuide,texelFetch(sourceGeometry,at,0)))continue;
        color+=w*texelFetch(sourceColor,at,0).rgb;total+=w;
    }
    target=vec4(total>0.?color/total:refColor,1.);
}
