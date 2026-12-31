// Fixed 24,608 byte std430 packet issued only by an opted-in scene.
// The header is zero on legacy scenes; no UBO widening.
layout(set=0,binding=12,std430) readonly buffer ClusteredLocalData { uint words[]; } clusterData;
const int clusterMaskBase=4104;
int clusterCell(vec3 point) {
    if(clusterData.words[0]!=0x504c4301u || clusterData.words[1]==0u || clusterData.words[1]>256u
       || probeData.localShadow[0].w!=0.0 || any(isnan(point)) || any(isinf(point)) || any(greaterThan(abs(point),vec3(1000100.0)))) return -1;
    ivec3 origin=ivec3(clusterData.words[2],clusterData.words[3],clusterData.words[4]);
    ivec3 cell=ivec3(floor(point/8.0))-origin;
    if(any(lessThan(cell,ivec3(0))) || any(greaterThanEqual(cell,ivec3(8,4,8)))) return -1;
    return (cell.z*4+cell.y)*8+cell.x;
}
int clusterNext(int cell,inout int word,inout uint bits) {
    while(bits==0u && word<7) { ++word; bits=clusterData.words[clusterMaskBase+cell*8+word]; }
    if(bits==0u) return -1;
    int id=word*32+findLSB(bits);
    bits &= bits-1u;
    return id<int(clusterData.words[1])?id:-1;
}
vec4 clusterVector(int id,int field) {
    int base=8+id*16+field*4;
    return uintBitsToFloat(uvec4(clusterData.words[base],clusterData.words[base+1],clusterData.words[base+2],clusterData.words[base+3]));
}
