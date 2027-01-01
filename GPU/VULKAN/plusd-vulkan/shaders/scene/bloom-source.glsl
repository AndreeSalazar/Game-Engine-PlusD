// Weighted linear HDR source; preserve original dark-tap denominator.
vec4 bloomSource(vec4 source,float exposure){
    if(source.a<0.) return vec4(0.);
    vec3 light=max(source.rgb*exposure,vec3(0.));
    float y=dot(light,vec3(.2126,.7152,.0722));
    float w=1./(1.+y);
    return vec4(light*(max(y-.85,0.)/max(y,.001))*w,w);
}
