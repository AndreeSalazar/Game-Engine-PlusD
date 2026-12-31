// World-space wave slopes. Fade frequencies that exceed the pixel footprint.
float waveSlope(float phase) {
    return cos(phase)*(1.0-smoothstep(0.55,2.2,fwidth(phase)));
}

// Recover the bed gradient in world metres, independent of camera angle.
vec2 waterBedGradient(vec2 metres, float depth) {
    vec2 dx=dFdx(metres), dy=dFdy(metres);
    float determinant=dx.x*dy.y-dx.y*dy.x;
    vec2 depthSlope=vec2(dFdx(depth),dFdy(depth));
    if(abs(determinant)>1e-5*length(dx)*length(dy)) {
        return (depthSlope.x*vec2(dy.y,-dy.x)+depthSlope.y*vec2(-dx.y,dx.x))
               /determinant;
    }
    return vec2(0.0);
}

// Intersect the refracted ray with a local plane derived from mesh depths.
float waterBedDistance(float depth, vec3 refracted, vec2 gradient) {
    float flatRate=max(0.32,-refracted.y);
    float depthRate=clamp(flatRate-dot(gradient,refracted.xz),flatRate*0.65,flatRate*1.65);
    return depth/depthRate;
}

vec3 shadeCoastalWater(vec3 point, float depth, vec3 direction, vec3 sun,
                       float direct, out vec3 normal, out vec4 reflection,
                       out float subpixelWaves) {
    vec2 metres=point.xz;
    float time=clock_data.seconds;
    float warp=5.0*(noise2(metres*0.12+vec2(time*0.028,0.0))-0.5);
    float crossWarp=4.0*(noise2(metres*0.23-vec2(0.0,time*0.044))-0.5);
    float swell=dot(metres,vec2(0.54,0.73))-time*1.08+warp;
    float crossed=dot(metres,vec2(-1.43,1.11))-time*1.64+crossWarp;
    float oblique=dot(metres,vec2(0.88,-0.46))-time*1.19-crossWarp;
    vec2 slope=vec2(0.022,0.030)*waveSlope(swell)
              +vec2(0.028,-0.015)*waveSlope(oblique)
              +vec2(-0.041,0.032)*waveSlope(crossed);
    slope+=vec2(0.039,0.016)*waveSlope(dot(metres,vec2(4.8,1.9))-time*2.1+warp*1.6);
    slope+=vec2(-0.014,0.035)*waveSlope(dot(metres,vec2(-5.5,13.0))-time*3.4-crossWarp*1.8);
    slope+=vec2(0.019,-0.008)*waveSlope(dot(metres,vec2(22.0,-9.0))-time*5.5+crossWarp*2.2);
    // Cross chop breaks long parallel bands. Each octave is filtered by the
    // pixel footprint inside waveSlope, so distant water does not sparkle.
    float chopA=dot(metres,vec2(3.1,7.4))-time*1.9+warp*1.8;
    float chopB=dot(metres,vec2(-7.8,2.6))+time*2.4-crossWarp*1.3;
    slope+=vec2(0.018,-0.011)*waveSlope(chopA);
    slope+=vec2(0.009,0.016)*waveSlope(chopB);
    slope*=mix(0.66,1.0,smoothstep(0.0,1.2,depth));
    float rain=precipitation();
    if(rain>0.0) slope+=rain*rainSlopes(metres);
    normal=normalize(vec3(-slope.x,1.0,-slope.y));

    vec3 reflected=reflect(direction,normal);
    vec3 refracted=refract(direction,normal,1.0/1.333);
    float ndv=clamp(dot(normal,-direction),0.0,1.0);
    float fresnel=0.02+0.98*pow(1.0-ndv,5.0);
    vec2 bedGradient=waterBedGradient(metres,depth);
    float path=waterBedDistance(depth,refracted,bedGradient);
    vec2 bed=metres+refracted.xz*min(path,8.0);
    vec3 extinction=vec3(0.66,0.29,0.19);
    vec3 transmission=exp(-extinction*path);
    mat2 rotation=mat2(0.8,0.6,-0.6,0.8);
    vec2 uv=bed/3.2;
    vec3 sediment=mix(texture(groundColor,uv).rgb,
                      texture(groundColor,rotation*uv*0.71+0.37).rgb,0.45);
    vec3 bottom=mix(vec3(0.31,0.25,0.15),sediment,0.68);

    // Direct sunlight is absorbed on its way to the bed and again to the eye.
    vec3 sunInWater=refract(-sun,vec3(0.0,1.0,0.0),1.0/1.333);
    float sunPath=depth/max(0.32,-sunInWater.y);
    vec2 litSurface=bed-sunInWater.xz*min(sunPath,8.0);
    float bend=noise2(litSurface*0.85+vec2(time*0.19,-time*0.11))-0.5;
    float phaseA=dot(litSurface,vec2(4.8,3.6))-time*1.7+bend*3.1;
    float phaseB=dot(litSurface,vec2(-4.1,5.7))+time*1.3-bend*2.2;
    float folds=waveSlope(phaseA)+0.79*waveSlope(phaseB+0.7*sin(phaseA));
    float footprint=max(fwidth(phaseA),fwidth(phaseB));
    float focus=(1.0-smoothstep(0.04,0.24,abs(folds)))
               *(1.0-smoothstep(0.32,1.4,footprint));
    float caustics=focus*smoothstep(0.04,0.23,depth)*(1.0-rain);
    vec3 solar=(0.36+0.36*caustics)*direct*max(sun.y,0.0)*keyLight()
              *exp(-extinction*sunPath);
    vec3 body=vec3(0.019,0.112,0.096)*(1.0-transmission)*skyLight()
             +bottom*transmission*(0.64*skyLight()+solar);
    vec3 reflectedSky=hazeSky(sky(point,reflected,4),reflected,point.y,clock_data.waterLevel,
                              clock_data.lightDir,skyLight(),keyLight(),sun);
    // Broaden the sky reflection as the wave spectrum becomes sub-pixel.
    // This approximates the lost normal variance instead of fading waves into
    // a perfectly smooth mirror at distance.
    float waveFootprint=max(fwidth(swell),fwidth(crossed));
    subpixelWaves=smoothstep(0.55,2.2,waveFootprint);
    float environmentWeight=mix(0.19,0.58,subpixelWaves)+rain*0.22;
    vec3 env=mix(reflectedSky,vec3(0.43,0.58,0.66)*skyLight(),environmentWeight);
    vec3 color=mix(body,env,fresnel);

    float gloss=clamp(0.11+0.15*rain+0.10*fwidth(swell),0.11,0.36);
    float glint=dielectricSpec(normal,-direction,sun,gloss);
    color+=keyLight()*direct*max(dot(normal,sun),0.0)*min(glint,3.0)*0.55;
    vec3 localGlints=sampleLocalLights(point,normal,-direction,vec3(0.0),gloss,false);
    color+=localGlints;

    // A flat shallow film is not a coast. Require a measured bed incline;
    // an authored shoreline mask is needed for flat shelves/vertical edges.
    float shore=smoothstep(0.001,0.02,length(bedGradient));
    float tide=depth+0.085*sin(swell)+0.06*sin(crossed);
    float edge=1.0-smoothstep(0.06,0.54,tide);
    vec2 foamUV=metres*5.8+vec2(time*0.3,-time*0.17);
    float foamPhase=tide*29.0-time*2.1;
    float breakup=groundNoise(foamUV);
    float lace=smoothstep(0.35,0.73,breakup+0.17*sin(foamPhase));
    // Keep resolved lace near the eye; fade unresolved detail to mean coverage
    // by pixel footprint (also handles FOV, grazing angle and fast movement).
    float foamFootprint=max(max(length(dFdx(foamUV)),length(dFdy(foamUV))),fwidth(foamPhase));
    lace=mix(lace,0.5,smoothstep(0.45,1.8,foamFootprint));
    float foam=clamp(shore*edge*lace*0.77,0.0,1.0);
    env+=localGlints;
    reflection=vec4(env, fresnel*(1.0-foam));
    return mix(color,vec3(0.77,0.83,0.79)*skyLight(),foam);
}
