// A changing outer contour from the visible lead's coverage, in display space.
// No history samples, alpha change, extra render targets or distortion of the face.
bool inkActor(ivec2 p) {
    return abs(texelFetch(sceneMotion,p,0).w)==8.;
}
vec3 inkContour(vec3 color,ivec2 p,ivec2 size,float depth,float amount) {
    if(inkActor(p)) return color;
    float scale=clamp(float(size.y)/720.,.75,3.);
    vec2 q=vec2(p)/scale;
    float tick=floor(probeData.winterSkyCamera[0].w*12.);
    float fibre=inkSeed(floor(vec2(q.x+.46*q.y,q.y-.47*q.x)*vec2(.73,.15))+tick);
    float wash=inkSeed(floor(q*.065)+vec2(tick,0.));
    float span=scale*(.8+amount*(1.6+1.7*wash+3.1*fibre*fibre));
    const vec2 axes[8]=vec2[8](vec2(0,1),vec2(0,-1),vec2(1,0),vec2(-1,0),
        vec2(.707,.707),vec2(-.707,.707),vec2(-.707,-.707),vec2(.707,-.707));
    float stroke=0.;
    for(int i=0;i<8;i++) {
        ivec2 tap=clamp(p+ivec2(round(axes[i]*span)),ivec2(0),size-1);
        if(!inkActor(tap)) continue;
        float z=texelFetch(geometry,tap,0).w;
        // An intervening railing, wall or platform must occlude the stroke.
        if(depth>0. && depth+.025<z) continue;
        stroke=1.;
        break;
    }
    if(stroke==0.) return color;
    vec3 tint=mix(vec3(.001,.002,.009),vec3(.48,.016,.032),
        smoothstep(.83,.99,fibre)*wash);
    return mix(color,tint,smoothstep(.04,.70,amount)*(.81+.18*wash));
}
