// Integrated sea-level haze plus a thinner background aerosol term.
// Below the reference level the dense layer has constant extinction.
float coastalFog(float eyeHeight, float hitHeight, float distance, float sea, uint weather) {
    if (isinf(sea)) {
        if(sea<0.0) return 1.0-exp(-distance*0.00085);
        float lowLayer=exp(-max(0.0,0.5*(hitHeight-eyeHeight))*0.021);
        float depth=max(distance-12.0,0.0);
        return 1.0-exp(-depth*(0.0020+0.0041*lowLayer));
    }

    float rain = float((weather>>27)&7u)/5.0;
    float falloff = mix(0.081,0.044,rain);
    float bottom = min(eyeHeight,hitHeight)-sea;
    float top = max(eyeHeight,hitHeight)-sea;
    float span = top-bottom;
    float above = max(top,0.0)-max(bottom,0.0);
    float below = max(span-above,0.0);
    float startDensity = exp(-max(bottom,0.0)*falloff);
    float slope = above*falloff;
    // The limit as slope approaches zero avoids cancellation on level rays.
    float average = slope<0.01 ? 1.0-0.5*slope : (1.0-exp(-slope))/slope;
    float layer = span<0.0001 ? startDensity : (below+above*startDensity*average)/span;
    // Coastal aerosol is unchanged for the original local scenes (<=4 km).
    // Above that band the background layer thins with altitude; integrate
    // exponential density along the same ray instead of constant extinction
    // through interplanetary-scale lengths. Artistic model, not full scattering.
    float background=0.00042;
    if(top>4000.0){
        float a=max(bottom-4000.0,0.0), b=max(top-4000.0,0.0);
        float highSpan=b-a;
        float density=exp(-a/8000.0);
        float s=highSpan/8000.0;
        float mean=s<0.01?1.0-0.5*s:(1.0-exp(-s))/s;
        background*=span<0.0001?density:(max(span-highSpan,0.0)+highSpan*density*mean)/span;
    }
    float extinction = background+layer*mix(0.0026,0.0070,rain);
    if ((weather & 0x80000000u) != 0u) {
        // Keep the shoulder camera clear. Upper silhouettes break through the street bank.
        float lo=max(bottom-6.0,0.0), hi=max(top-6.0,0.0);
        float h=(hi-lo)*0.18;
        float density=exp(-lo*0.18);
        float avg=h<0.01 ? 1.0-0.5*h : (1.0-exp(-h))/h;
        float weighted=span<0.0001 ? density :
            (max(span-(hi-lo),0.0)+(hi-lo)*density*avg)/span;
        return 1.0-exp(-distance*extinction-max(distance-4.0,0.0)*(0.0045+0.024*weighted));
    }

    return 1.0-exp(-distance*extinction);
}

// Extra extinction for the winter front; used identically by lighting and compose.
float winterStormHaze(float base, float distance, float storm) {
    return 1.0-(1.0-base)*exp(-max(distance-3.0,0.0)*storm*0.016);
}

vec3 coastalAirlight(vec3 ambient, vec3 sunColor, float alignment, float sunElevation, float sea) {
    if(isinf(sea)&&sea>0.0) return vec3(0.48,0.61,0.76)*ambient;
    vec3 light = vec3(0.59,0.71,0.79)*ambient;
    if (!isinf(sea)) {
        float towardSun = pow(max(alignment,0.0),10.0);
        float warm = 1.0-smoothstep(0.04,0.35,sunElevation);
        light += sunColor*mix(vec3(0.13,0.15,0.16),vec3(0.31,0.16,0.07),warm)*towardSun;
    }
    return light;
}

vec3 hazeSky(vec3 radiance, vec3 direction, float eyeHeight, float sea, uint weather,
             vec3 ambient, vec3 sunlight, vec3 sun) {
    if (isinf(sea)) {
        if(sea<0.0) return radiance;
        vec3 horizon=coastalAirlight(ambient,sunlight,dot(direction,sun),sun.y,sea);
        return mix(radiance,horizon,0.83*(1.0-smoothstep(-0.08,0.36,direction.y)));
    }

    const float distance = 2000.0;
    float origin = max(eyeHeight,sea);
    float endpoint = origin+direction.y*distance;
    float haze = coastalFog(origin,endpoint,distance,sea,weather);
    vec3 tint = coastalAirlight(ambient,sunlight,dot(direction,sun),sun.y,sea);
    return mix(radiance,tint,haze*(1.0-smoothstep(0.02,0.19,direction.y)));
}

// Signed-normalised octahedral direction, encoded by the render pass.
vec3 fogWorldUp(uint packed) {
    vec2 oct = unpackSnorm2x16(packed);
    vec3 up = vec3(oct,1.0-abs(oct.x)-abs(oct.y));
    vec2 signs = mix(vec2(-1.0),vec2(1.0),greaterThanEqual(up.xy,vec2(0.0)));
    up.xy -= signs*max(-up.z,0.0);
    return normalize(up);
}
