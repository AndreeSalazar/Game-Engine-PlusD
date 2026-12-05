bool thinSurface(float layer) {
    return layer==6.0 || layer==10.0;
}

// A neighbouring texel can contribute coverage only at a depth consistent
// with the visible thin surface. Opaque surfaces in front retain their edge.
void gatherThinEdge(ivec2 samplePixel, vec4 center, vec4 neighbor, float depth,
                    float footprint, inout vec3 color, inout float coverage) {
    bool centerThin = thinSurface(center.a);
    if (centerThin==thinSurface(neighbor.a) || neighbor.a<0.0) return;

    float other = texelFetch(geometry,samplePixel,0).w;
    float tolerance = 0.002+max(depth,other)*0.001;
    bool ordered = centerThin ? (other<=0.0 || other>=depth-tolerance)
                              : (depth<=0.0 || other<=depth+tolerance);
    if (!ordered) return;

    float thinLayer = centerThin ? center.a : neighbor.a;
    bool hair = thinLayer==6.0;
    bool foliage = thinLayer==10.0;
    float splat = centerThin ? 0.095 : 0.075;
    if (hair) splat = centerThin ? 0.13 : 0.09;
    else if (foliage) splat = centerThin ? 0.112 : 0.055;
    float weight = footprint*splat;
    color += neighbor.rgb*weight;
    coverage += weight;
}
