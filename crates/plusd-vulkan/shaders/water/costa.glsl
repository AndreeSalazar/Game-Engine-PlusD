// World-space wave slopes. Fade frequencies that exceed the pixel footprint.
float waveSlope(float phase) {
    return cos(phase)*(1.0-smoothstep(0.55,2.2,fwidth(phase)));
}

vec3 shadeCoastalWater(vec2 metres, float depth, vec3 direction, vec3 sun,
                       float direct, out vec3 normal) {
    float time=clock_data.seconds;
    float warp=5.0*(noise2(metres*0.12+vec2(time*0.028,0.0))-0.5);
    float crossWarp=4.0*(noise2(metres*0.23-vec2(0.0,time*0.044))-0.5);
    float swell=dot(metres,vec2(0.54,0.73))-time*1.08+warp;
    float crossed=dot(metres,vec2(-1.43,1.11))-time*1.64+crossWarp;
    vec2 slope=vec2(0.032,0.043)*waveSlope(swell)
              +vec2(-0.041,0.032)*waveSlope(crossed);
    slope+=vec2(0.039,0.016)*waveSlope(dot(metres,vec2(4.8,1.9))-time*2.1+warp*1.6);
    slope+=vec2(-0.014,0.035)*waveSlope(dot(metres,vec2(-5.5,13.0))-time*3.4-crossWarp*1.8);
    slope+=vec2(0.019,-0.008)*waveSlope(dot(metres,vec2(22.0,-9.0))-time*5.5+crossWarp*2.2);
    slope*=mix(0.66,1.0,smoothstep(0.0,1.2,depth));
    float rain=precipitation();
    if(rain>0.0) slope+=rain*rainSlopes(metres);
    normal=normalize(vec3(-slope.x,1.0,-slope.y));

    vec3 reflected=reflect(direction,normal);
    vec3 refracted=refract(direction,normal,1.0/1.333);
    float ndv=clamp(dot(normal,-direction),0.0,1.0);
    float fresnel=0.02+0.98*pow(1.0-ndv,5.0);
    float path=depth/max(0.32,-refracted.y);
    vec2 bed=metres+refracted.xz*min(path,8.0);
    vec3 transmission=exp(-vec3(0.66,0.29,0.19)*path);
    vec3 bottom=texture(groundColor,bed/3.2).rgb;
    bottom=mix(vec3(0.31,0.25,0.15),bottom,0.68);
    float causticPhase=dot(bed,vec2(4.8,3.6))-time*1.7+warp*1.4;
    float crossPhase=dot(bed,vec2(-4.1,5.7))+time*1.3+crossWarp;
    float folds=abs(waveSlope(causticPhase)+waveSlope(crossPhase));
    float caustics=smoothstep(1.0,1.86,folds)*smoothstep(0.02,0.18,depth)*exp(-depth*0.86);
    bottom*=0.72+0.23*direct+0.48*caustics*direct*(1.0-rain);
    vec3 body=vec3(0.019,0.112,0.096)*(1.0-transmission)*skyLight()
             +bottom*transmission*(0.64*skyLight()+0.36*direct*keyLight());
    vec3 env=mix(sky(reflected),vec3(0.43,0.58,0.66)*skyLight(),0.19+rain*0.22);
    vec3 color=mix(body,env,fresnel);

    float gloss=clamp(0.11+0.15*rain+0.10*fwidth(swell),0.11,0.36);
    float glint=dielectricSpec(normal,-direction,sun,gloss);
    color+=keyLight()*direct*max(dot(normal,sun),0.0)*min(glint,3.0)*0.55;

    // Depth contours keep the wash parallel to the actual shore.
    float tide=depth+0.085*sin(swell)+0.06*sin(crossed);
    float edge=(1.0-smoothstep(0.06,0.54,tide));
    float breakup=groundNoise(metres*5.8+vec2(time*0.3,-time*0.17));
    float lace=smoothstep(0.35,0.73,breakup+0.17*sin(tide*29.0-time*2.1));
    return mix(color,vec3(0.77,0.83,0.79)*skyLight(),clamp(edge*lace*0.77,0.0,1.0));
}
