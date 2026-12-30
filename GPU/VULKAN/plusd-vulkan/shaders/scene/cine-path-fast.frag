#version 450
// RT-REC-01: same tap order and weights, defer incompatible guide reads.
layout(binding=1) uniform sampler2D geometry;
layout(binding=7) uniform sampler2D material;
layout(binding=11) uniform sampler2D signal;
layout(push_constant) uniform Filter {layout(offset=84) float stride;} pc;
layout(location=0) out vec4 result;

void addTap(ivec2 q,ivec2 size,vec4 g,vec3 n,vec3 mat,float depthLimit,
            float w,inout vec3 sum,inout float weight){
 if(any(lessThan(q,ivec2(0))) || any(greaterThanEqual(q,size))) return;
 vec4 s=texelFetch(signal,q,0);
 if(s.a<.5) return;
 vec4 gj=texelFetch(geometry,q,0);
 if(abs(g.w-gj.w)>depthLimit) return;
 float alignment;
 if(all(equal(g.xyz,gj.xyz))) alignment=dot(n,n);
 else alignment=dot(n,normalize(gj.xyz));
 if(alignment<.95) return;
 vec3 dm=abs(mat-texelFetch(material,q,0).rgb);
 if(max(max(dm.x,dm.y),dm.z)>.045) return;
 sum+=s.rgb*w;weight+=w;
}
void main(){
 ivec2 p=ivec2(gl_FragCoord.xy), size=textureSize(signal,0);
 vec4 v=texelFetch(signal,p,0);
 if(v.a<.5){result=vec4(0);return;}
 vec4 g=texelFetch(geometry,p,0);
 vec3 n=normalize(g.xyz), mat=texelFetch(material,p,0).rgb;
 vec3 sum=v.rgb;float weight=1.,limit=max(.035,.03*g.w);
 int t=int(pc.stride);
 addTap(p+ivec2(-t,-t),size,g,n,mat,limit,.5,sum,weight);
 addTap(p+ivec2(0,-t),size,g,n,mat,limit,.75,sum,weight);
 addTap(p+ivec2(t,-t),size,g,n,mat,limit,.5,sum,weight);
 addTap(p+ivec2(-t,0),size,g,n,mat,limit,.75,sum,weight);
 addTap(p+ivec2(t,0),size,g,n,mat,limit,.75,sum,weight);
 addTap(p+ivec2(-t,t),size,g,n,mat,limit,.5,sum,weight);
 addTap(p+ivec2(0,t),size,g,n,mat,limit,.75,sum,weight);
 addTap(p+ivec2(t,t),size,g,n,mat,limit,.5,sum,weight);
 result=vec4(sum/weight,1.);
}
