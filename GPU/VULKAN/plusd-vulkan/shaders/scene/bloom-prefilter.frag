#version 450
layout(binding=0) uniform sampler2D sceneHDR;
layout(binding=11) uniform sampler2D halfBloom;
layout(push_constant) uniform OutputSettings {vec4 oldX; vec4 oldY; vec4 oldZ; vec4 oldLens; layout(offset=64) float focal; float historyValid; float sunX; float sunY; float sunZ; float materialView; float rightX; float rightY; float rightZ; float planarEnabled; uint fogUp; layout(offset=108) uint lightDir; uint keyCloud; uint skyAmbient; float strength; float exposure;} settings;
layout(location=0) out vec4 result;
#include "bloom-source.glsl"
void main(){
    ivec2 p=ivec2(gl_FragCoord.xy), size=textureSize(sceneHDR,0),base=p*2;
    bool quarter=settings.materialView==50.;
    ivec2 inputSize=quarter?textureSize(halfBloom,0):size;
    vec4 sum=vec4(0.);float count=0.;
    for(int y=0;y<2;y++) for(int x=0;x<2;x++){
        ivec2 t=base+ivec2(x,y);
        if(any(greaterThanEqual(t,inputSize)))continue;
        if(quarter){
            ivec2 footprint=min(ivec2(2),size-t*2);
            float area=float(footprint.x*footprint.y);
            sum+=texelFetch(halfBloom,t,0)*area;count+=area;
        }else{
            sum+=bloomSource(texelFetch(sceneHDR,t,0),exp2(settings.exposure));count+=1.;
        }
    }
    result=sum/max(1.,count);
}
