#version 450
// Both depth variants keep the exact deformation/projection path. MASK
// exposes its two required varyings; opaque depth exports position only.
#if defined(PLUSD_MASK_SHADOW) || defined(PLUSD_DEPTH_SHADOW)
#define SCENE_OUT(loc)
#define SCENE_FLAT_OUT(loc)
#else
#define SCENE_OUT(loc) layout(location=loc) out
#define SCENE_FLAT_OUT(loc) layout(location=loc) flat out
#endif
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location=2) in float material;
#ifdef PLUSD_DEPTH_SHADOW
float surface_type;
#else
layout(location=2) flat out float surface_type;
#endif
SCENE_OUT(3) vec2 local_xz;
SCENE_OUT(4) vec3 ray;
SCENE_OUT(0) vec3 surface_normal;
SCENE_OUT(1) float altitude;
layout(push_constant) uniform Camera {
    vec4 eye_aspect;
    vec4 right_focal;
    vec4 up_near;
    vec4 forward_far;
    float seconds;
    layout(offset=72) float previous_seconds;
    layout(offset=80) vec4 actor_transform;
    float walk_time;
    float walk_weight;
    float idle_time;
} camera;

layout(location=3) in vec3 base_color;
layout(location=4) in vec4 strandFrame;
SCENE_OUT(5) vec3 tint;
layout(location=5) in vec3 atlas_uv;
#ifdef PLUSD_DEPTH_SHADOW
vec3 material_uv;
#else
layout(location=12) out vec3 material_uv;
#endif
layout(set=0,binding=0,std430) readonly buffer Motion { uint data[]; } motion;
#include "scene-probe-data.glsl"
#include "materials/winter-wind.glsl"
#include "materials/deep-snow.glsl"

mat4 jointPose(uint base,uint joint,uint frame) {
    uint offset=base+12u*(frame*motion.data[2]+joint);
    mat4 m=mat4(1.0);
    for(uint row=0;row<3;row++) for(uint col=0;col<4;col++)
        m[col][row]=uintBitsToFloat(motion.data[offset+row*4u+col]);
    return m;
}
mat4 sampleJointAt(uint joint,float phase,vec3 animation,bool previous) {
    uint base=9u+5u*motion.data[1];
    uint frames=motion.data[3];
    uint a=uint(phase);
    float weight=animation.y;
    uint extra=base+12u*frames*motion.data[2];
    // Bit 1 denotes the optional Director palette; bit 0 is valid history.
    bool directed=probeData.animation.w>=2.0;
    uint legacyCount=uint(motion.data.length());
    if(directed) legacyCount-=3u+24u*motion.data[2];
    mat4 locomotion;
    if(directed){
        uint palette=legacyCount+2u+(previous?12u*motion.data[2]:0u);
        locomotion=jointPose(palette,joint,0u);
    }else{
    bool blend=animation.x>=0.0 && extra<legacyCount && weight<1.0;
    mat4 walking=mat4(0.0);
    if (!blend || weight>0.0)
        walking=(1.0-fract(phase))*jointPose(base,joint,a)+fract(phase)*jointPose(base,joint,min(a+1u,frames-1u));
    locomotion=walking;
    if(blend){
        uint count=motion.data[extra];
        float t=fract(animation.z/uintBitsToFloat(motion.data[extra+1u]))*float(count-1u);
        mat4 idle=(1.0-fract(t))*jointPose(extra+2u,joint,uint(t))+fract(t)*jointPose(extra+2u,joint,min(uint(t)+1u,count-1u));
        locomotion=idle*(1.0-weight)+walking*weight;
    }
    }
    if(!directed && !previous && probeData.eye.w>=1.0 && extra+1u<legacyCount){
        uint action=extra+2u+12u*motion.data[2]*motion.data[extra];
        if(action+1u<legacyCount && motion.data[action]>=0x50414331u && motion.data[action]<=0x50414334u){
            float u=clamp(probeData.eye.w-1.,0.,1.);
            uint n=motion.data[action+1u];
            uint clipBase=action+2u+motion.data[2];
            // PAC2 / PAC3 have four / eight independent ranges.
            if(motion.data[action]!=0x50414331u){
                uint count=motion.data[action]>=0x50414333u?8u:4u;
                uint slot=min(uint(u*float(count)),count-1u);
                n/=count;
                clipBase+=slot*n*motion.data[2]*12u;
                u=u*float(count)-float(slot);
            }
            float frame=u*float(n-1u);
            mat4 pose=(1.-fract(frame))*jointPose(clipBase,joint,uint(frame))+fract(frame)*jointPose(clipBase,joint,min(uint(frame)+1u,n-1u));
            // PAC4 marks planted joints with a negative mask. Strides take priority.
            float mask=uintBitsToFloat(motion.data[action+2u+joint]);
            if(mask<0.) mask=-mask*(1.-smoothstep(0.,.8,weight));
            float envelope=smoothstep(0.,.08,u)*(1.-smoothstep(.88,1.,u))*mask;
            locomotion=locomotion*(1.-envelope)+pose*envelope;
        }
    }
    return locomotion;
}
mat4 sampleBodyPose(uvec4 joints, vec4 weights, float phase, vec3 animation,bool previous) {
    mat4 pose=mat4(0.0);
    for(int j=0;j<4;j++) if(weights[j]>0.0)
        pose+=weights[j]*sampleJointAt(joints[j],phase,animation,previous);
    return pose;
}

float walkPhase(float walkTime, float seconds) {
    float time=walkTime<0.0?seconds:walkTime;
    return fract(time/uintBitsToFloat(motion.data[4]))*float(motion.data[3]-1u);
}

mat2 actorRotation(float yaw) {
    float c=cos(yaw),s=sin(yaw);
    return mat2(c,-s,s,c);
}

vec3 actorPosition(vec3 point, vec3 pivot, vec4 transform, float walkTime) {
    if(walkTime<0.0) return point;
    point.xz=actorRotation(transform.w)*(point.xz-pivot.xz)+pivot.xz;
    return point+transform.xyz;
}

mat4 sampleRibbonPose(uint vertex, vec3 point, vec3 pivot, float phase, vec3 animation, float seconds,bool previous) {
    uint head=motion.data[8]&2047u;
    mat4 pose=sampleJointAt(head,phase,animation,previous);
    if(probeData.animation.w>=2.0) return pose;
    // Each strand is stored as pairs of eight vertices running from root to tip.
    uint ribbonVertex=vertex-motion.data[1];
    float tip=float((ribbonVertex/2u)%8u)/7.0;
    if(tip>0.0 && ribbonVertex/16u < (motion.data[8]>>11)){
        float lag=0.075*tip*tip;
        float duration=uintBitsToFloat(motion.data[4]);
        float walkSeconds=animation.x<0.0?seconds:animation.x;
        float delayed=fract(max(0.0,walkSeconds-lag)/duration)*float(motion.data[3]-1u);
        mat4 past=sampleJointAt(head,delayed,vec3(animation.xy,max(0.0,animation.z-lag)),previous);
        vec3 delta=((past-pose)*vec4(point-pivot,1.0)).xyz;
        pose[3].xyz+=delta*min(1.0,0.028/max(length(delta),0.0001));
    }
    return pose;
}

vec3 ribbonOffset(vec3 axis, vec3 n, vec3 facing, float width) {
    vec3 side=cross(axis,normalize(facing));
    if(dot(side,side)<1e-8) side=cross(axis,n);
    return side*(width*inversesqrt(max(dot(side,side),1e-8)));
}

SCENE_OUT(7) vec3 viewNormal;
SCENE_FLAT_OUT(8) mat3 worldToView;
SCENE_OUT(6) float ribbon_side;
SCENE_OUT(11) vec4 surfaceMotion;
SCENE_FLAT_OUT(13) vec4 actorAnchor;
void main() {
    actorAnchor=vec4(0);
    // Static authored fixture only: provoking vertex is a face ID when mesh
    // topology has been audited. Not a general object ID or runtime admission.
    if(material==438.0) actorAnchor.xyz=vec3(float(gl_VertexIndex)+1.0,strandFrame.xy);
    if(material==437.0 && camera.walk_time>=0.0 && motion.data.length()>=9 && motion.data[1]!=0u){
        vec3 root=uintBitsToFloat(uvec3(motion.data[5],motion.data[6],motion.data[7]));
        actorAnchor=vec4(root+camera.actor_transform.xyz,1.0);
    }
    ribbon_side = 0.0;
    surfaceMotion=vec4(0.0);
    tint = base_color;
    material_uv = atlas_uv;
    vec3 point=position;
    vec3 n=normal;
    float kind=material;
    if(material==37.0) kind=16.0; // terrain-coloured skirt at the foot of a scan
    if(material==39.0 || material==424.0){
        // Piles are generated once from the GLB's height envelope. Weather
        // thickens them around their ground contact, with no per-frame mesh upload.
        float dose=mix(0.76,1.17,smoothstep(0.0,22.0,probeData.winterWeather.y));
        float thick=max(0.0,atlas_uv.x);
        point.y+=thick*(dose-1.0);
        n=normalize(mix(vec3(0.0,1.0,0.0),n,min(dose,1.0)));
        if(material==424.0 && probeData.winterContactLook.y>0.5){
            vec3 foot=deepSnowStep(point-vec3(0.0,thick*dose,0.0))*(1.0-0.29*base_color.x);
            // Do not expose a dark hole cut through thin snow into the buried skirt.
            float limiter=smoothstep(0.012,0.100,thick*dose);
            point.y+=foot.x*limiter;
            n=normalize(n-vec3(foot.y,0.0,foot.z)*limiter);
        }
        material_uv.x=thick*dose;
        kind=16.0;
    }
    if(material==38.0 && probeData.winterSkyCamera[1].w<0.5) kind=17.0;
    if(material==30.0 || material==31.0) {
        // cam from the visible scene, not the light-space camera of the shadow pass.
        vec2 delta=point.xz-probeData.winterSkyCamera[0].xz;
        float d=max(0.001,length(delta));
        float t=clamp((d-15.0)/12.0,0.0,1.0);
        float dose=mix(0.51,1.0,smoothstep(0.0,27.0,probeData.winterWeather.y));
        float fade=dose*(1.0-t*t*(3.0-2.0*t));
        float lift=base_color.y*fade;
        vec2 liftSlope=fade*vec2(normal.z,base_color.x)
                      -base_color.y*dose*(6.0*t*(1.0-t)/12.0)*(delta/d);
        vec2 slope=normal.xy+liftSlope;
        if(material==31.0){
            // Preserve the bound skirt, but start with a tangent that matches
            // the ground along the join. The shadow pass uses this same shape.
            float raw=lift-0.065;
            float s=clamp(abs(raw)/0.11,0.0,1.0);
            float soft=raw*s*(2.0-s);
            point.y+=0.065+soft;
            slope=normal.xy+liftSlope*(4.0*s-3.0*s*s);
            tint=atlas_uv;
            material_uv=vec3(max(soft,0.0),0.0,31.0);
        }else{
            point.y+=lift;
            tint=vec3(0.0,base_color.z,0.0);
            material_uv.z=30.0;
        }
        n=normalize(vec3(-slope.x,1.0,-slope.y));
        kind=16.0;
    }
    if(material==433.0) point.x+=probeData.refugeCup.z;
    if(material==432.0) {
        point.x+=probeData.refugeCup.x;
        // Keep its own surface tag so composition never treats the moving cup as static history.
    }
    if(material==33.0 || material==34.0) {
        if(material==33.0){
            vec4 door=probeData.refugeDoor;
            mat2 turn=mat2(door.z,-door.w,door.w,door.z);
            point.xz=door.xy+turn*(point.xz-door.xy);
            n.xz=turn*n.xz;
        }else{
            vec4 lid=probeData.refugeChest;
            mat2 turn=mat2(lid.z,-lid.w,lid.w,lid.z);
            point.yz=lid.xy+turn*(point.yz-lid.xy);
            n.yz=turn*n.yz;
        }
        kind=17.0;
        if(material==33.0 && mod(probeData.serviceLights[0].w,8.0)>=4.0){
            kind=435.0;
            material_uv=position-probeData.refugeOriginLamp.xyz;
        }
    }
    if(material==27.0) {
        material_uv.z=27.0;
        vec3 cover=deepSnowSurface(point,base_color);
        point.y+=cover.x;
        n=normalize(n-vec3(cover.y,0.0,cover.z)*n.y);
        kind=16.0;
    }
    // Fab scan fragments have their own range, sharing the existing stage transform
    // packet only in the opt-in Fab mode. Outer fragments retain original atlas UV.
    if(material>=360.0 && material<424.0){
        int piece=int(material)-360;
        vec4 pose=probeData.fracturePoses[piece];
        if(pose.w<0.5){gl_Position=vec4(2,2,0,1);return;}
        vec4 pivot=probeData.fractureRigid[piece*2];
        if(pivot.w>0.5){
            vec4 q=probeData.fractureRigid[piece*2+1];
            vec3 v=point-pivot.xyz;
            vec3 t=2.0*cross(q.xyz,v);
            point=pivot.xyz+v+q.w*t+cross(q.xyz,t);
            vec3 nt=2.0*cross(q.xyz,n);
            n+=q.w*nt+cross(q.xyz,nt);
        }
        point+=pose.xyz;
        kind=17.0;
        if(fract(material)>0.25){
            kind=25.0;
            material_uv=position;
        }
    }
    if(material>=40.0 && material<360.0){
        bool deformableBeam=material>=296.0;
        bool detailCap=material>=232.0;
        bool bakedCap=material>=168.0;
        bool detailed=!bakedCap && material>=104.0;
        int piece=int(material)-(deformableBeam?296:(detailCap?232:(bakedCap?168:(detailed?104:40))));
        vec4 pose=probeData.fracturePoses[piece];
        bool chipped=pose.w==2.0 || pose.w==4.0;
        bool valid=deformableBeam?pose.w==1.0:(detailCap?pose.w==4.0:(bakedCap?pose.w==3.0:(chipped==detailed)));
        if(pose.w<0.5 || !valid){gl_Position=vec4(2,2,0,1);return;}
        material_uv=position;
        vec4 pivot3=probeData.fractureRigid[piece*2];
        if(pivot3.w>0.5){
            vec4 q=probeData.fractureRigid[piece*2+1];
            vec3 v=point-pivot3.xyz;
            vec3 t=2.0*cross(q.xyz,v);
            point=pivot3.xyz+v+q.w*t+cross(q.xyz,t);
            vec3 nt=2.0*cross(q.xyz,n);
            n+=q.w*nt+cross(q.xyz,nt);
        }else{
            vec4 roll=probeData.fractureRolls[piece];
            if(abs(roll.z)>0.00001 || roll.w<0.0){
                mat2 rot=mat2(roll.w,roll.z,-roll.z,roll.w);
                point.xy=roll.xy+rot*(point.xy-roll.xy);
                n.xy=rot*n.xy;
            }
        }
        point+=pose.xyz;
        // Separate cut faces from the original surface; all remain out of static history.
        float code=fract(material)*4.0;
        float family=floor(code);
        bool inside=bakedCap || fract(code)>0.25;
        if(deformableBeam){
            vec4 loadVisual=probeData.fractureRolls[piece];
            if(loadVisual.w>0.5 && fract(code)<0.65){
                float r=loadVisual.x;
                tint=r<0.7?mix(vec3(0.035,0.26,0.32),vec3(0.98,0.58,0.03),r/0.7)
                    :mix(vec3(0.98,0.58,0.03),vec3(1.0,0.038,0.015),clamp((r-0.7)/0.3,0.0,1.0));
            }
            inside=fract(code)>0.25;
        }
        kind=family==3.0?(inside?25.0:24.0):(inside?21.0:18.0)+family;
        if(deformableBeam && fract(code)>0.65) kind=12.0;
    }
    if(material==3.0 && motion.data[1]>0u && uint(gl_VertexIndex)>=motion.data[0]){
        actorAnchor.w=-1.; // Skinned lead. The atlas and the crowd use separate paths.
        uint vertex=uint(gl_VertexIndex)-motion.data[0];
        vec3 animation=vec3(camera.walk_time,camera.walk_weight,camera.idle_time);
        float phase=walkPhase(animation.x,camera.seconds);
        vec3 previousPoint=point;
        bool trackSurface=false;

        vec3 pivot=uintBitsToFloat(uvec3(motion.data[5],motion.data[6],motion.data[7]));
        mat4 pose=mat4(0.0);
        if(vertex<motion.data[1]){
            uint k=9u+5u*vertex;
            uvec2 packed=uvec2(motion.data[k],motion.data[k+1u]);
            uvec4 ids=uvec4(packed.x&65535u,packed.x>>16,packed.y&65535u,packed.y>>16);
            vec4 weights=vec4(unpackUnorm2x16(motion.data[k+2u]),unpackUnorm2x16(motion.data[k+3u]));
            weights/=max(dot(weights,vec4(1.0)),0.00001);
            uint skinKind=motion.data[k+4u];
            // Authored optional prop visibility during a pose override; all its
            // triangles are independently marked in the asset.
            if(probeData.eye.w>=1.0 && (skinKind&0x80000000u)!=0u){gl_Position=vec4(2,2,0,1);return;}
            pose=sampleBodyPose(ids,weights,phase,animation,false);
            kind=float(skinKind&0x7fffffffu);
            trackSurface=camera.up_near.w>=0.0 && mod(probeData.animation.w,2.0)>0.5 &&
                      (kind==3.0 || kind==4.0 || kind==5.0) && strandFrame.w==0.0;
            if(trackSurface){
                vec3 oldAnimation=probeData.animation.xyz;
                float oldPhase=walkPhase(oldAnimation.x,camera.previous_seconds);
                mat4 oldPose=sampleBodyPose(ids,weights,oldPhase,oldAnimation,true);
                previousPoint=actorPosition(pivot+(oldPose*vec4(point-pivot,1.0)).xyz,
                                            pivot,probeData.transform,oldAnimation.x);
            }
        } else {
            pose=sampleRibbonPose(vertex,point,pivot,phase,animation,camera.seconds,false);
            ribbon_side=float((vertex-motion.data[1])%2u);
            trackSurface=camera.up_near.w>=0.0 && mod(probeData.animation.w,2.0)>0.5;
            if(trackSurface){
                vec3 oldAnimation=probeData.animation.xyz;
                float oldPhase=walkPhase(oldAnimation.x,camera.previous_seconds);
                mat4 oldPose=sampleRibbonPose(vertex,point,pivot,oldPhase,oldAnimation,camera.previous_seconds,true);
                previousPoint=actorPosition(pivot+(oldPose*vec4(point-pivot,1.0)).xyz,
                                            pivot,probeData.transform,oldAnimation.x);
                if(strandFrame.w!=0.0){
                    vec3 oldNormal=mat3(oldPose)*normal;
                    vec3 oldAxis=mat3(oldPose)*strandFrame.xyz;
                    if(oldAnimation.x>=0.0){
                        mat2 oldTurn=actorRotation(probeData.transform.w);
                        oldNormal.xz=oldTurn*oldNormal.xz;
                        oldAxis.xz=oldTurn*oldAxis.xz;
                    }
                    previousPoint+=ribbonOffset(oldAxis,oldNormal,probeData.eye.xyz-previousPoint,strandFrame.w);
                }
            }
            kind=6.0;
        }
        point=pivot+(pose*vec4(point-pivot,1.0)).xyz;
        n=mat3(pose)*normal;
        vec3 strandAxis=mat3(pose)*strandFrame.xyz;
        point=actorPosition(point,pivot,camera.actor_transform,animation.x);
        if(animation.x>=0.0){
            mat2 turn=actorRotation(camera.actor_transform.w);
            n.xz=turn*n.xz;
            strandAxis.xz=turn*strandAxis.xz;
        }
        if(strandFrame.w!=0.0) {
            vec3 facing=camera.up_near.w<0.0 ? -camera.forward_far.xyz : camera.eye_aspect.xyz-point;
            point+=ribbonOffset(strandAxis,n,facing,strandFrame.w);
        }
        if(trackSurface){
            vec3 delta=previousPoint-point;
            surfaceMotion=vec4(dot(delta,camera.right_focal.xyz),
                               -dot(delta,camera.up_near.xyz),
                               dot(delta,camera.forward_far.xyz),1.0);
        }
    }
    if(material==10.0 || material==12.0 || material==13.0){
        bool anchored=material!=10.0;
        float flexibility=anchored?min(length(n),1.0):1.0;
        if(anchored) {
            kind=10.0;
            n=normalize(n);
        }
        float phase=point.x*1.7+point.z*0.8;
        float amplitude=material==13.0?0.21:(material==12.0?0.073:0.025);
        float wind=amplitude*flexibility*sin(phase+camera.seconds*1.5);
        point.x+=wind;
        if(camera.up_near.w>=0.0){
            float oldWind=amplitude*flexibility*sin(phase+camera.previous_seconds*1.5);
            surfaceMotion=vec4((oldWind-wind)*vec3(camera.right_focal.x,-camera.up_near.x,camera.forward_far.x),1.0);
        }
    }
    float flex=material==17.0?atlas_uv.z-round(atlas_uv.z):0.0;
    if(flex>0.0){
        float phase=dot(point.xz,vec2(0.39,0.24));
        vec2 wind=winterWindAxis()*flex;
        float now=sin(phase+camera.seconds*1.6)+0.24*sin(phase*2.1+camera.seconds*3.2);
        float storm=probeData.winterWeather.x;
        float t=probeData.winterWeather.w;
        if(storm>0.0) now+=storm*(0.21+0.88*winterWindGust(t));
        point.xz+=wind*now;
        if(camera.up_near.w>=0.0){
            float old=sin(phase+camera.previous_seconds*1.6)
                     +0.24*sin(phase*2.1+camera.previous_seconds*3.2);
            if(storm>0.0){
                float prevT=max(0.0,t-clamp(camera.seconds-camera.previous_seconds,0.0,0.15));
                old+=storm*(0.21+0.88*winterWindGust(prevT));
            }
            vec3 move=vec3(wind.x,0,wind.y)*(old-now);
            surfaceMotion=vec4(dot(move,camera.right_focal.xyz),-dot(move,camera.up_near.xyz),
                               dot(move,camera.forward_far.xyz),1.0);
        }
    }
    vec3 delta = point - camera.eye_aspect.xyz;
    float depth = dot(delta, camera.forward_far.xyz);
    float near_plane = camera.up_near.w;
    float far_plane = camera.forward_far.w;
    gl_Position = vec4(
        dot(delta, camera.right_focal.xyz) * camera.right_focal.w / camera.eye_aspect.w,
        -dot(delta, camera.up_near.xyz) * camera.right_focal.w,
        (depth - near_plane) * far_plane / (far_plane - near_plane),
        depth
    );
    worldToView=transpose(mat3(camera.right_focal.xyz,-camera.up_near.xyz,camera.forward_far.xyz));
    viewNormal=vec3(dot(n,camera.right_focal.xyz),-dot(n,camera.up_near.xyz),dot(n,camera.forward_far.xyz));
    if(camera.up_near.w<0.0){
        // Orthographic light space; the radius is supplied by the cascade.
        gl_Position=vec4(dot(delta,camera.right_focal.xyz)/camera.right_focal.w,
                        -dot(delta,camera.up_near.xyz)/camera.right_focal.w,
                        depth/camera.forward_far.w,1.0);
        if(material==1.0 || material==2.0) gl_Position=vec4(2,2,2,1);
    }
    surface_normal = n;
    altitude = point.y;
    surface_type = kind;
    local_xz = point.xz;
    ray = delta;
    if (material == 2.0 && camera.up_near.w>=0.0) {
        gl_Position = vec4(position.xy, 0.99999994, 1.0);
        ray = camera.forward_far.xyz + (position.x * camera.eye_aspect.w * camera.right_focal.xyz
            - position.y * camera.up_near.xyz) / camera.right_focal.w;
    }
}
