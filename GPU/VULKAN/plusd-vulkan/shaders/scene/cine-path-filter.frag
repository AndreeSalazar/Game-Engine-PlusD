#version 450
// RT-REC-01: equivalent guarded filter using resident frame textures.
layout(binding=1) uniform sampler2D geometry;
layout(binding=7) uniform sampler2D material;
layout(binding=11) uniform sampler2D signal;
#ifdef PLUSD_CINE_DELTA_PASS
layout(binding=12) uniform sampler2D rawSignal;
#endif
layout(push_constant) uniform Filter {layout(offset=84) float stride;} pc;
layout(location=0) out vec4 result;
void main(){
 ivec2 p=ivec2(gl_FragCoord.xy), size=textureSize(signal,0);
 vec4 v=texelFetch(signal,p,0);
 if(v.a<.5){result=vec4(0);return;}
 vec4 g=texelFetch(geometry,p,0);
 vec3 n=normalize(g.xyz), m=texelFetch(material,p,0).rgb;
 vec3 sum=v.rgb; float weight=1.;
 for(int dy=-1;dy<=1;dy++) for(int dx=-1;dx<=1;dx++){
  if(dx==0 && dy==0) continue;
  ivec2 q=p+ivec2(dx,dy)*int(pc.stride);
  if(any(lessThan(q,ivec2(0))) || any(greaterThanEqual(q,size))) continue;
  vec4 s=texelFetch(signal,q,0);
  if(s.a<.5) continue;
  vec4 gj=texelFetch(geometry,q,0);
  vec3 dm=abs(m-texelFetch(material,q,0).rgb);
  if(dot(n,normalize(gj.xyz))<.95 || abs(g.w-gj.w)>max(.035,.03*g.w) ||
     max(max(dm.x,dm.y),dm.z)>.045) continue;
  float w=(dx!=0 && dy!=0)?.5:.75;
  sum+=s.rgb*w;weight+=w;
 }
#ifdef PLUSD_CINE_DELTA_PASS
 // Preserve the previous final RGBA16F rounding before subtraction.
 // The signed difference itself is packed as RGBA16F once for all consumers.
 vec3 f=sum/weight;
 vec3 rounded=vec3(unpackHalf2x16(packHalf2x16(f.xy)),unpackHalf2x16(packHalf2x16(vec2(f.z,0.))).x);
 result=vec4(rounded-texelFetch(rawSignal,p,0).rgb,1.);
#else
 result=vec4(sum/weight,1.);
#endif
}
