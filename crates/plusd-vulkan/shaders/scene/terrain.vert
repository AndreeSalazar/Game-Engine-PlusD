#version 450
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location=2) in float material;
layout(location=2) flat out float surface_type;
layout(location=3) out vec2 local_xz;
layout(location=4) out vec3 ray;
layout(location = 0) out vec3 surface_normal;
layout(location = 1) out float altitude;
layout(push_constant) uniform Camera {
    vec4 eye_aspect;
    vec4 right_focal;
    vec4 up_near;
    vec4 forward_far;
    float seconds;
    layout(offset=80) vec4 actor_transform;
    float walk_time;
} camera;

layout(location=3) in vec3 base_color;
layout(location=5) out vec3 tint;
layout(set=0,binding=0,std430) readonly buffer Motion { uint data[]; } motion;
mat4 jointPose(uint joint,uint frame) {
    uint offset=9u+5u*motion.data[1]+12u*(frame*motion.data[2]+joint);
    mat4 m=mat4(1.0);
    for(uint row=0;row<3;row++) for(uint col=0;col<4;col++)
        m[col][row]=uintBitsToFloat(motion.data[offset+row*4u+col]);
    return m;
}
layout(location=6) out float ribbon_side;
void main() {
    ribbon_side = 0.0;
    tint = base_color;
    vec3 point=position;
    vec3 n=normal;
    float kind=material;
    if(material==3.0 && motion.data[1]>0u && uint(gl_VertexIndex)>=motion.data[0]){
        uint vertex=uint(gl_VertexIndex)-motion.data[0];
        float phase=fract((camera.walk_time<0.0?camera.seconds:camera.walk_time)/uintBitsToFloat(motion.data[4]))*float(motion.data[3]-1u);
        uint a=uint(phase), b=min(a+1u,motion.data[3]-1u);
        vec3 pivot=uintBitsToFloat(uvec3(motion.data[5],motion.data[6],motion.data[7]));
        mat4 pose=mat4(0.0);
        if(vertex<motion.data[1]){
            uint k=9u+5u*vertex;
            uvec2 packed=uvec2(motion.data[k],motion.data[k+1u]);
            uvec4 ids=uvec4(packed.x&65535u,packed.x>>16,packed.y&65535u,packed.y>>16);
            vec4 weights=vec4(unpackUnorm2x16(motion.data[k+2u]),unpackUnorm2x16(motion.data[k+3u]));
            weights/=max(dot(weights,vec4(1.0)),0.00001);
            for(int j=0;j<4;j++) if(weights[j]>0){
                pose+=weights[j]*((1.0-fract(phase))*jointPose(ids[j],a)+fract(phase)*jointPose(ids[j],b));
            }
            kind=float(motion.data[k+4u]);
        } else {
            uint head=motion.data[8]&2047u;
            pose=(1.0-fract(phase))*jointPose(head,a)+fract(phase)*jointPose(head,b);
            // The exported strips have eight pairs of vertices from root to tip.
            float tip=float(((vertex-motion.data[1])/2u)%8u)/7.0;
            if ((vertex-motion.data[1])/16u < (motion.data[8]>>11)) point.x+=0.006*tip*tip*sin(camera.seconds*5.1+point.z*4.0);
            ribbon_side=float((vertex-motion.data[1])%2u);
            kind=6.0;
        }
        point=pivot+(pose*vec4(point-pivot,1.0)).xyz;
        n=mat3(pose)*normal;
        if(camera.walk_time>=0.0){
            float c=cos(camera.actor_transform.w),s=sin(camera.actor_transform.w);
            mat2 turn=mat2(c,-s,s,c);
            vec3 anchor=pivot;
            point.xz=turn*(point.xz-anchor.xz)+anchor.xz;
            n.xz=turn*n.xz;
            point+=camera.actor_transform.xyz;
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
    surface_normal = n;
    altitude = position.y;
    surface_type = kind;
    local_xz = point.xz;
    ray = delta;
    if (material == 2.0) {
        gl_Position = vec4(position.xy, 0.99999994, 1.0);
        ray = camera.forward_far.xyz + (position.x * camera.eye_aspect.w * camera.right_focal.xyz
            - position.y * camera.up_near.xyz) / camera.right_focal.w;
    }
}
