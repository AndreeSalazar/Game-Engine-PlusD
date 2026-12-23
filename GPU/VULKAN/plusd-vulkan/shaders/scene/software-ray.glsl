// Ordinary GLSL storage loads and arithmetic, no ray-query/ray-tracing extension.
// Binding 0 is the scene packet: this variant has actor count zero.
layout(std430,binding=0) readonly buffer StaticRayPacket {uint words[];} swrt;
const uint SWRT_MAGIC=0x52545357u;
bool swrtEnabled(){return swrt.words.length()>=9 && swrt.words[1]==0u && swrt.words[2]==SWRT_MAGIC;}
vec3 swrtVec(uint offset){
    return uintBitsToFloat(uvec3(swrt.words[offset],swrt.words[offset+1u],swrt.words[offset+2u]));
}
vec2 swrtUv(uint offset){
    return uintBitsToFloat(uvec2(swrt.words[offset],swrt.words[offset+1u]));
}
bool swrtBox(vec3 origin,vec3 dir,vec3 lo,vec3 hi,float limit){
    float nearT=0.0,farT=limit;
    for(int j=0;j<3;j++){
        if(abs(dir[j])<1e-9){
            if(origin[j]<lo[j] || origin[j]>hi[j]) return false;
        }else{
            float a=(lo[j]-origin[j])/dir[j],b=(hi[j]-origin[j])/dir[j];
            nearT=max(nearT,min(a,b));farT=min(farT,max(a,b));
            if(nearT>farT) return false;
        }
    }
    return true;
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
bool swrtTrace(vec3 origin,vec3 dir,bool anyHit,out uint triangle,out vec2 bary){
    triangle=0u;bary=vec2(0.0);
    if(!swrtEnabled()) return false;
    uint count=swrt.words[3], base=9u+count*10u, i=0u;
    float closest=100.0;
    bool found=false;
    for(int visit=0;visit<1024 && i<count;visit++){
        uint at=9u+i*10u;
        if(!swrtBox(origin,dir,swrtVec(at),swrtVec(at+3u),closest)){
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
