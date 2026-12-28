// Ordinary GLSL storage loads and arithmetic, no ray-query/ray-tracing extension.
// Binding 9 holds the independent static BVH, not the actor pose.
layout(std430,binding=9) readonly buffer StaticRayPacket {uint words[];} swrt;
const uint SWRT_MAGIC=0x52545357u;
bool swrtEnabled(){return swrt.words.length()>=9 && swrt.words[1]==0u && swrt.words[2]==SWRT_MAGIC;}
vec3 swrtVec(uint offset){
    return uintBitsToFloat(uvec3(swrt.words[offset],swrt.words[offset+1u],swrt.words[offset+2u]));
}
vec2 swrtUv(uint offset){
    return uintBitsToFloat(uvec2(swrt.words[offset],swrt.words[offset+1u]));
}
bool swrtBox(vec3 origin,vec3 inverse,bvec3 parallel,vec3 lo,vec3 hi,float limit){
    vec3 a=(lo-origin)*inverse, b=(hi-origin)*inverse;
    // Parallel axes impose no interval while inside the slab. Outside,
    // a strictly negative exit rejects the box even at a zero entry.
    vec3 enter=mix(min(a,b),vec3(0.),parallel);
    vec3 leave=mix(max(a,b),mix(vec3(-1.),vec3(limit),lessThanEqual(max(lo-origin,origin-hi),vec3(0.))),parallel);
    return max(max(enter.x,enter.y),max(enter.z,0.))<=min(min(leave.x,leave.y),min(leave.z,limit));
}
bool swrtTriangle(vec3 origin,vec3 dir,uint t,inout float closest,out vec2 bary){
    vec3 a=swrtVec(t),e=swrtVec(t+3u)-a,f=swrtVec(t+6u)-a;
    vec3 p=cross(dir,f);
    float det=dot(e,p);
    if(abs(det)<1e-10) return false;
    vec3 s=origin-a;
    float u=dot(s,p)/det;
    if(u<0.0 || u>1.0) return false;
    vec3 q=cross(s,e);
    float v=dot(dir,q)/det, d=dot(f,q)/det;
    if(v<0.0 || u+v>1.0 || d<=0.0002 || d>=closest) return false;
    closest=d;bary=vec2(u,v);return true;
}
// Stackless preorder scan, escape skips a subtree. Budget exhaustion returns
// miss (raster fallback), never a potentially non-nearest partial reflection.
bool swrtFinite(vec3 origin,vec3 dir,bool anyHit,float limit,int budget,out uint triangle,out vec2 bary){
    triangle=0u;bary=vec2(0.0);
    if(!swrtEnabled()) return false;
    uint count=swrt.words[3], base=9u+count*10u, i=0u;
    float closest=limit;
    bvec3 parallel=lessThan(abs(dir),vec3(1e-9));
    vec3 inverse=1./mix(dir,vec3(1.),parallel);
    bool found=false;
    for(int visit=0;visit<budget && i<count;visit++){
        uint at=9u+i*10u;
        if(!swrtBox(origin,inverse,parallel,swrtVec(at),swrtVec(at+3u),closest)){
            i=swrt.words[at+6u];continue;
        }
        uint first=swrt.words[at+7u], n=swrt.words[at+8u];
        for(uint j=0u;j<n;j++){
            uint t=base+(first+j)*20u;
            vec2 bc;
            if(swrtTriangle(origin,dir,t,closest,bc)){
                triangle=t;bary=bc;found=true;
                if(anyHit) return true;
            }
        }
        i++;
    }
    return i==count && found;
}
bool swrtTrace(vec3 origin,vec3 dir,bool anyHit,out uint triangle,out vec2 bary){
    return swrtFinite(origin,dir,anyHit,100.0,1024,triangle,bary);
}

// Static reflected radiance. Backfaces shade using the side seen by the ray.
// On an incomplete traversal keep the original environment and allow SSR.
bool worldRay(vec3 origin,vec3 ray,vec3 sun,out vec3 radiance) {
    uint t; vec2 bc;
    if(!swrtEnabled() || swrt.words[5]!=1u ||
       !swrtFinite(origin,ray,false,32.0,384,t,bc)) return false;
    vec3 a=swrtVec(t),u=swrtVec(t+3u)-a,v=swrtVec(t+6u)-a;
    vec3 p=a+bc.x*u+bc.y*v;
    vec3 normal=normalize(cross(u,v));
    if(dot(normal,ray)>0.) normal=-normal;
    vec3 tint=swrtVec(t+16u);
    bool emissive=uintBitsToFloat(swrt.words[t+15u])==436.;
    radiance=tint;
    if(!emissive){
        vec3 irradiance=skyLight()*(.26+.16*normal.y)+keyLight()*max(0.,dot(normal,sun))*.45;
        for(int i=0;i<int(probeData.header.z);++i){
            ScenePointLight l=probeData.pointLights[i];
            vec3 d=l.positionRadius.xyz-p;
            float d2=max(.04,dot(d,d));
            float atten=max(0.,1.-d2/max(.01,l.positionRadius.w*l.positionRadius.w));
            irradiance+=l.colorLumens.rgb*(l.colorLumens.w*.012*atten*atten/(1.+d2))
                *max(0.,dot(normal,d)*inversesqrt(d2));
        }
        radiance*=min(irradiance,vec3(3.));
    }
    radiance=mix(radiance,skyLight()*.28,smoothstep(18.,32.,distance(p,origin)));
    return true;
}
