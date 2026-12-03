#version 450
layout(location = 0) in vec3 surface_normal;
layout(location = 1) in float altitude;
layout(location=2) flat in float surface_type;
layout(location=3) in vec2 local_xz;
layout(location = 0) out vec4 target;

layout(location=4) in vec3 ray;
layout(location=5) in vec3 tint;
layout(location=6) in float ribbon_side;
layout(push_constant) uniform Clock { layout(offset=64) float seconds; float material_view; layout(offset=108) uint lightDir; uint keyCloud; uint skyAmbient; float strength; float ev; } clock_data;
bool hasCycle() { return clock_data.lightDir!=0u; }
vec3 lightDirection() { return hasCycle()?normalize(unpackUnorm4x8(clock_data.lightDir).xyz*2.0-1.0):normalize(vec3(-0.44,0.29,-0.85)); }
vec3 keyLight() { return hasCycle()?unpackUnorm4x8(clock_data.keyCloud).rgb*clock_data.strength:vec3(1.0); }
vec3 skyLight() { vec4 s=unpackUnorm4x8(clock_data.skyAmbient); return hasCycle()?s.rgb*(5.0*s.a):vec3(1.0); }
float cloudBias() {return hasCycle()?(unpackUnorm4x8(clock_data.keyCloud).a-0.5)*0.42:0.0;}
vec3 exposed(vec3 c) {
    vec3 linear = max(c * exp2(clock_data.ev), vec3(0.0));
    if ((clock_data.lightDir >> 24) != 2u) return linear;
    // Smooth shoulder above 0.7; scale RGB together to preserve chromaticity.
    float peak = max(max(linear.r, linear.g), linear.b);
    if (peak <= 0.7) return linear;
    float excess = peak - 0.7;
    float mapped = 0.7 + 0.3 * excess / (excess + 0.3);
    return linear * (mapped / peak);
}

float hash(vec2 p) {
    vec3 h = fract(p.xyx * 0.1031);
    h += dot(h, h.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}

float noise2(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f*f*(3.0-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),
               mix(hash(i+vec2(0,1)),hash(i+1.0),f.x),f.y);
}

float cloudDensity(vec2 p) {
    p += vec2(clock_data.seconds * 0.009, 0.0);
    return 0.50*noise2(p) + 0.28*noise2(p*2.07+9.2)
         + 0.15*noise2(p*4.13) + 0.07*noise2(p*8.3);
}

vec3 sky(vec3 dir) {
    float elevation = max(dir.y,0.0);
    vec3 clear = mix(vec3(0.59,0.71,0.79),vec3(0.11,0.34,0.66),sqrt(elevation));
    float align = max(dot(dir,lightDirection()),0.0);
    clear *= skyLight();
    clear += keyLight()*vec3(0.95,0.75,0.46)*(0.28*pow(align,80.0)+smoothstep(0.99988,0.99998,align));
    vec2 p = dir.xz / max(elevation,0.08) * 1.4;
    float density = cloudDensity(p)+cloudBias();
    float cover = smoothstep(0.46,0.69,density)*smoothstep(0.015,0.12,elevation);
    float edgeLight = clamp((density-cloudBias()-cloudDensity(p+normalize(lightDirection().xz)*0.16))*4.0+0.52,0.0,1.0);
    return mix(clear,mix(vec3(0.40,0.49,0.60),vec3(0.99,0.96,0.88),edgeLight)*skyLight(),cover);
}

float filteredWave(vec2 k, float omega, float warp) {
    float phase = dot(local_xz,k) + clock_data.seconds*omega + warp;
    return cos(phase)*(1.0-smoothstep(0.6,2.5,fwidth(phase)));
}

void main() {
    vec3 direction = normalize(ray);
    if (surface_type == 2.0) {
        target = vec4(exposed(sky(direction)),1.0);
        return;
    }
    vec3 sun = lightDirection();
    // Project the same translating cloud field onto a nominal 700 m sky layer.
    vec2 cloudUV = (local_xz/700.0 + sun.xz/sun.y)*1.4;
    float direct = mix(1.0,0.56,smoothstep(0.46,0.69,cloudDensity(cloudUV)+cloudBias()));
    float patchiness = noise2(local_xz*0.085) * 0.65 + noise2(local_xz*0.37)*0.35;
    vec3 sand = mix(vec3(0.23,0.18,0.105),vec3(0.40,0.33,0.21),patchiness);
    vec3 color;
    if (surface_type == 1.0) {
        float depth = max(surface_normal.y,0.0);
        float warp = 3.2*noise2(local_xz*0.073 + clock_data.seconds*0.025);
        vec2 slope = vec2(0.045,0.019)*filteredWave(vec2(0.7,0.29),1.1,warp)
                   + vec2(-0.027,0.052)*filteredWave(vec2(-1.25,2.15),-1.7,warp)
                   + vec2(0.032,0.018)*filteredWave(vec2(3.7,1.8),2.6,-warp)
                   + vec2(-0.015,0.023)*filteredWave(vec2(-5.3,6.2),-3.2,warp);
        vec3 n = normalize(vec3(-slope.x,1.0,-slope.y));
        float ndv = clamp(dot(n,-direction),0.0,1.0);
        float fresnel = 0.02 + 0.98*pow(1.0-ndv,5.0);
        vec3 reflected = reflect(direction,n);
        vec3 transmission = exp(-vec3(0.78,0.34,0.23)*depth/max(0.30,ndv));
        vec3 body = mix(vec3(0.018,0.124,0.106),sand,transmission);
        // Broaden the reflected sky lobe to soften cloud edges over unresolved ripples.
        vec3 env = mix(sky(reflected),vec3(0.44,0.59,0.67)*skyLight(),0.35);
        color = mix(body*(0.64*skyLight()+0.36*direct*keyLight()),env,fresnel);
        color += keyLight()*vec3(1.0,0.87,0.65)*direct*pow(max(dot(reflected,sun),0.0),180.0)*0.62;
        float foam = (1.0-smoothstep(0.05,0.75,depth))
                   * smoothstep(0.57,0.82,noise2(local_xz*2.0+clock_data.seconds*0.21));
        color = mix(color,vec3(0.79,0.83,0.78)*skyLight(),foam*0.77);
    } else if (surface_type >= 3.0 && surface_type < 7.0) {
        vec3 n = normalize(surface_normal);
        float diffuse = max(dot(n,sun),0.0);
        float highlight = pow(max(dot(reflect(-sun,n),-direction),0.0),48.0);
        vec3 hemi=mix(vec3(0.16,0.12,0.10),vec3(0.47,0.55,0.64),0.5+0.5*n.y);
        vec3 halfVector=normalize(sun-direction);
        vec3 skinDiffuse=vec3(diffuse);
        if(surface_type==4.0) { // skin: wrapped direct light and broad, warm scatter
            // Wider angular response for red than blue at the light terminator.
            vec3 wrap=vec3(0.43,0.24,0.12);
            if (clock_data.material_view!=5.0)
                skinDiffuse=clamp((dot(n,sun)+wrap)/(1.0+wrap),0.0,1.0);
            highlight=0.32*pow(max(dot(n,halfVector),0.0),32.0);
        } else if(surface_type==5.0) { // eyes: tight corneal highlight
            highlight=3.2*pow(max(dot(n,halfVector),0.0),155.0);
        } else if(surface_type==6.0) { // hair ribbons are double-sided
            float strandLight=abs(dot(n,sun));
            diffuse=0.28+0.72*strandLight;
            // Follow the deformed strip along a line of constant ribbon width.
            vec3 strand = dFdx(ray)*dFdy(ribbon_side) - dFdy(ray)*dFdx(ribbon_side);
            float strandLength = length(strand);
            if (strandLength > 1e-8) {
                float along = dot(strand/strandLength, halfVector);
                float across = max(1.0 - along*along, 0.0);
                highlight = (0.58*pow(across,18.0) + 0.16*pow(across,4.0))*strandLight;
            } else {
                highlight = 0.0;
            }
        }
        // Character lighting calibration: SixNG daylight, sunny 16:00.
        const vec3 keyColor=vec3(1.0,0.980393,0.932444)*0.946757;
        vec3 lighting=hemi*skyLight()+direct*(surface_type==4.0?skinDiffuse:vec3(diffuse))*(hasCycle()?keyLight():keyColor);
        vec3 specular=keyLight()*vec3(0.20,0.18,0.16)*direct*highlight;
        color=tint*lighting+specular;
        int mode=int(clock_data.material_view);
        if(mode>=1 && mode<=4) {
            if(mode==1) target=vec4(tint,1.0);
            if(mode==2) target=vec4(n*0.5+0.5,1.0);
            if(mode==3) target=vec4(lighting,1.0);
            if(mode==4) target=vec4(specular,1.0);
            return;
        }
    } else {
        vec3 n = normalize(surface_normal);
        vec3 grass = mix(vec3(0.060,0.115,0.041),vec3(0.21,0.245,0.085),patchiness);
        float rock = smoothstep(0.09,0.55,1.0-n.y+0.12*(patchiness-0.5));
        vec3 ground = mix(grass,sand*0.90,rock);
        vec3 ambient = mix(vec3(0.18,0.19,0.16),vec3(0.37,0.43,0.50),n.y*0.5+0.5);
        if (surface_type==7.0) { ambient *= tint.r; if (!hasCycle()) direct *= tint.g; }
        color = ground*(ambient*skyLight() + direct*keyLight()*vec3(0.99,0.89,0.72)*max(dot(n,sun),0.0));
    }
    float haze = 1.0-exp(-length(ray)*0.00085);
    target = vec4(exposed(mix(color,vec3(0.59,0.71,0.79)*skyLight(),haze)),1.0);
}
