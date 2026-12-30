#version 450
layout(binding=12) uniform sampler2D radianceTiles;
layout(push_constant) uniform TileVertexSettings {
    vec4 oldX;
    layout(offset=84) float materialView;
} tile;
const vec2 tileCorners[6]=vec2[](vec2(0,0),vec2(1,0),vec2(1,1),
                                  vec2(0,0),vec2(1,1),vec2(0,1));
void main(){
 if(tile.materialView==31.0){
    ivec2 listSize=textureSize(radianceTiles,0);
    int instance=gl_InstanceIndex;
    uvec4 b=uvec4(round(texelFetch(radianceTiles,ivec2(instance%listSize.x,instance/listSize.x),0)*255.));
    uint id=b.x|(b.y<<8u)|(b.z<<16u)|(b.w<<24u);
    vec2 base=vec2(id%uint(listSize.x),id/uint(listSize.x))*4.;
    vec2 extent=tile.oldX.xy;
    vec2 p=base+tileCorners[gl_VertexIndex]*min(vec2(4),extent-base);
    gl_Position=vec4(2.*p/extent-1.,0,1.);
    return;
 }
 vec2 corner=vec2((gl_VertexIndex<<1)&2,gl_VertexIndex&2);
 gl_Position=vec4(corner*2.0-1.0,0.0,1.0);
}
