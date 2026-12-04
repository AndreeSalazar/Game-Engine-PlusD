// Costa cloud layer, in world metres. All views sample the same drifting field.
const float cloudBase = 480.0;
const float cloudTop = 1050.0;

float cloudVolumeNoise(vec3 p) {
    float slice = floor(p.y);
    float f = fract(p.y);
    vec2 offset = vec2(31.7,12.3);
    return mix(noise2(p.xz+offset*slice),
               noise2(p.xz+offset*(slice+1.0)),f*f*(3.0-2.0*f));
}

vec2 cloudWind() {
    return clock_data.seconds*vec2(7.2,2.5);
}

float cloudDensityAt(vec3 point, float cover, float footprint) {
    float height = (point.y-cloudBase)/(cloudTop-cloudBase);
    if (height<=0.0 || height>=1.0) return 0.0;
    vec2 metres = point.xz-cloudWind();
    vec2 p = metres*0.00073;
    float weather = 0.70*noise2(p)+0.30*noise2(p*2.3+vec2(4.1,8.2));
    float amount = weather+cover-mix(0.47,0.66,height);
    if (amount<=0.0) return 0.0;

    vec3 cell = vec3(metres.x*0.0024,height*3.1,metres.y*0.0024);
    float broadWeight = 1.0-smoothstep(210.0,680.0,footprint);
    float detailWeight = 1.0-smoothstep(70.0,260.0,footprint);
    float erosion = 0.21*(1.0-mix(0.5,cloudVolumeNoise(cell),broadWeight))
                  + 0.075*(1.0-mix(0.5,cloudVolumeNoise(cell*2.6+vec3(5.0,7.0,2.0)),detailWeight));
    float shape = smoothstep(0.0,0.18,height)*(1.0-smoothstep(0.64,1.0,height));
    return smoothstep(0.0,0.30,amount-erosion)*shape;
}

float cloudCover() {
    float weather = hasCycle()?unpackUnorm4x8(clock_data.keyCloud).a:0.1;
    return 0.10+weather*0.39;
}

// A short integration along the same solar ray lights the scene beneath clouds.
float cloudSunAtSurface(vec3 point, vec3 sun) {
    if (sun.y<=0.0 || point.y>=cloudTop) return 1.0;
    float cover = cloudCover();
    float a = max(0.0,cloudBase+150.0-point.y)/max(0.10,sun.y);
    float b = max(0.0,cloudBase+300.0-point.y)/max(0.10,sun.y);
    // Below the cutoff, fade the approximation before the long horizon rays.
    float depth = cloudDensityAt(point+sun*a,cover,160.0)+cloudDensityAt(point+sun*b,cover,160.0);
    return mix(1.0,exp(-0.64*depth),smoothstep(0.10,0.23,sun.y));
}

vec3 sky(vec3 origin, vec3 direction, int steps) {
    vec3 sun = lightDirection();
    vec3 skyTint = skyLight();
    vec3 sunTint = keyLight();
    float elevation = max(direction.y,0.0);
    float align = max(dot(direction,sun),0.0);
    float horizon = exp(-6.4*elevation);
    float lowSun = 1.0-smoothstep(0.03,0.35,sun.y);
    vec3 clear = mix(vec3(0.085,0.27,0.62),vec3(0.64,0.75,0.83),horizon)*skyTint;
    clear += sunTint*(vec3(0.48,0.23,0.08)*lowSun*horizon*pow(align,5.0)
                   + vec3(0.95,0.78,0.55)*0.32*pow(align,58.0));
    clear += sunTint*vec3(1.0,0.91,0.74)*smoothstep(0.999982,0.999991,align);
    if (direction.y<=0.025 || origin.y>=cloudTop) return clear;

    float start = max(0.0,(cloudBase-origin.y)/direction.y);
    float end = min(14000.0,(cloudTop-origin.y)/direction.y);
    if (start>=end) return clear;

    float cover = cloudCover();
    float segment = (end-start)/float(steps);
    float forward = 0.25*pow(align,6.0)+0.36*pow(align,27.0);
    vec3 ambient = vec3(0.40,0.47,0.58)*skyTint;
    vec3 scattering = vec3(0.0);
    float transmission = 1.0;
    float phase = noise2(direction.xz*vec2(17.0,19.0)+vec2(4.7,0.3));
    for (int i=0; i<steps; ++i) {
        float offset = 0.5+0.24*cos(6.283185*(phase+float(i)*0.618034));
        float distance = start+(float(i)+offset)*segment;
        vec3 point = origin+direction*distance;
        float density = cloudDensityAt(point,cover,segment);
        if (density<=0.0) continue;

        float towardLight = cloudDensityAt(point+sun*110.0,cover,segment);
        float sunVisibility = exp(-2.2*towardLight-0.45*density);
        float height = clamp((point.y-cloudBase)/(cloudTop-cloudBase),0.0,1.0);
        vec3 light = ambient*(0.72+0.37*height)
                   + sunTint*(0.66+forward)*sunVisibility*smoothstep(-0.04,0.12,sun.y);
        float extinction = exp(-0.010*density*segment);
        scattering += transmission*(1.0-extinction)*light;
        transmission *= extinction;
        if (transmission<0.015) break;
    }

    float clarity = exp(-0.00016*start)*smoothstep(0.04,0.13,direction.y);
    return mix(clear,clear*transmission+scattering,clarity);
}
