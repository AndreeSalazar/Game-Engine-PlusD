// Use the existing material tag as a hair mask and reject foreground bleed.
// Runs only on the boundary between hair and another surface.
void gatherHairEdge(ivec2 samplePixel, vec4 center, vec4 neighbor, float depth,
                    float footprint, inout vec3 color, inout float coverage) {
    bool hair=center.a==6.0;
    if(hair==(neighbor.a==6.0) || neighbor.a<0.0) return;
    float other=texelFetch(geometry,samplePixel,0).w;
    float tolerance=0.002+max(depth,other)*0.001;
    bool ordered=hair ? (other<=0.0 || other>=depth-tolerance)
                      : (depth<=0.0 || other<=depth+tolerance);
    if(!ordered) return;
    float weight=footprint*(hair?0.095:0.075);
    color+=neighbor.rgb*weight;
    coverage+=weight;
}
