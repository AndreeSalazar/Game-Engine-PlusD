// Bounded perspective coverage for a single opted-in local emitter.
// Packet matches the shared terrain vertex shader's camera transform.
layout(binding=8) uniform sampler2D localSpotDepth;
vec3 localShadowGeometryNormal;

float spotVisibility(int index, vec3 point, vec3 normal, float fallback) {
    vec4 direction=probeData.localShadow[0];
    if(direction.w!=float(index+1)) return fallback;
    // BRDF micro-normal maps do not change the actual receiver plane.
    normal=dot(localShadowGeometryNormal,normal)<0.0?-localShadowGeometryNormal:localShadowGeometryNormal;
    vec4 projection=probeData.localShadow[1];
    vec3 origin=probeData.pointLights[index].positionRadius.xyz;
    vec3 reference=abs(direction.y)>0.95?vec3(0,0,1):vec3(0,1,0);
    vec3 right=normalize(cross(reference,direction.xyz));
    vec3 up=cross(direction.xyz,right);
    vec3 delta=point-origin;
    vec4 forward=vec4(direction.xyz,projection.z);
    float z=dot(delta,forward.xyz);
    if (z<=projection.y || z>=forward.w) return fallback;
    vec2 ndc=vec2(dot(delta,right.xyz),-dot(delta,up.xyz))*projection.x/z;
    float edge=max(abs(ndc.x),abs(ndc.y));
    if(edge>=0.98) return fallback;

    ivec2 size=textureSize(localSpotDepth,0);
    float texel=2.0*z/(projection.x*float(size.x));
    float grazing=1.0-clamp(dot(normal,normalize(-delta)),0.0,1.0);
    // Bias in world metres before the perspective depth transform. Use a
    // normal offset and a small depth offset to avoid coincident self-shadow.
    float bias=clamp(texel*(0.35+0.40*grazing),0.004,0.035);
    delta+=normal*bias;
    z=dot(delta,forward.xyz);
    if(z<=projection.y || z>=forward.w) return fallback;
    ndc=vec2(dot(delta,right.xyz),-dot(delta,up.xyz))*projection.x/z;
    vec2 pixel=(ndc*0.5+0.5)*vec2(size)-0.5;
    // Each PCF sample belongs to a different light ray. Compare it with
    // the tangent plane at that ray, not with a constant central depth;
    // otherwise grazing siding and snow self-shadow in periodic stripes.
    float planeDistance=dot(normal,delta);
    ivec2 nearest=ivec2(floor(pixel+0.5));
    float lit=0.0, weights=0.0;
    for(int y=-1;y<=1;++y) for(int x=-1;x<=1;++x){
        ivec2 tap=clamp(nearest+ivec2(x,y),ivec2(0),size-1);
        vec2 tent=max(vec2(0.0),1.5-abs(vec2(tap)-pixel));
        float w=tent.x*tent.y;
        vec2 sampleNdc=(vec2(tap)+0.5)*2.0/vec2(size)-1.0;
        vec3 ray=forward.xyz+(right*sampleNdc.x-up*sampleNdc.y)/projection.x;
        float denominator=dot(normal,ray);
        float receiver=z;
        if(abs(denominator)>0.005 && denominator*planeDistance>0.0){
            float intersection=planeDistance/denominator;
            if(intersection>projection.y && intersection<forward.w)
                receiver=intersection;
        }
        receiver=max(receiver-bias*0.5,projection.y);
        float depth=(receiver-projection.y)*forward.w/((forward.w-projection.y)*receiver);
        lit+=w*step(depth,texelFetch(localSpotDepth,tap,0).r);
        weights+=w;
    }
    // Keep the existing proxy outside the fitted light frustum, not a hard edge.
    return mix(lit/max(weights,0.001),fallback,smoothstep(0.88,0.98,edge));
}