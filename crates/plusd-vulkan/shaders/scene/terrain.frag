#version 450
layout(binding=1) uniform sampler2D groundColor;
layout(binding=2) uniform sampler2D groundSurface;
layout(location = 0) in vec3 surface_normal;
layout(location = 1) in float altitude;
layout(location=2) flat in float surface_type;
layout(location=3) in vec2 local_xz;
layout(location = 0) out vec4 target;
layout(location = 1) out vec4 geometry;
layout(location=7) in vec3 viewNormal;
layout(location=8) flat in mat3 worldToView;

layout(location=4) in vec3 ray;
layout(location=5) in vec3 tint;
layout(location=6) in float ribbon_side;
layout(push_constant) uniform Clock { layout(offset=64) float seconds; float material_view; layout(offset=108) uint lightDir; uint keyCloud; uint skyAmbient; float strength; float ev; } clock_data;
bool hasCycle() { return clock_data.lightDir!=0u; }
vec3 lightDirection() { return hasCycle()?normalize(unpackUnorm4x8(clock_data.lightDir).xyz*2.0-1.0):normalize(vec3(-0.44,0.29,-0.85)); }
vec3 keyLight() { return hasCycle()?unpackUnorm4x8(clock_data.keyCloud).rgb*clock_data.strength:vec3(1.0); }
vec3 skyLight() { vec4 s=unpackUnorm4x8(clock_data.skyAmbient); return hasCycle()?s.rgb*(5.0*s.a):vec3(1.0); }
float cloudBias() {return hasCycle()?(unpackUnorm4x8(clock_data.keyCloud).a-0.5)*0.42:0.0;}
float hash(vec2 p) {
    vec3 h = fract(p.xyx * 0.1031);
    h += dot(h, h.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}

float precipitation(){return float(clock_data.lightDir>>27)/5.0;}

// Radial gradients in overlapping cells give falling rain independent impact times.
vec2 rainSlopes(vec2 metres) {
    vec2 grid=metres*4.0;
    float resolved=1.0-smoothstep(0.08,0.4,max(length(dFdx(grid)),length(dFdy(grid))));
    vec2 tilt=vec2(0.0);
    for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){
        vec2 cell=floor(grid)+vec2(x,y);
        vec2 centre=cell+vec2(hash(cell+2.0),hash(cell+17.0));
        vec2 d=grid-centre;
        float radius=length(d);
        float age=fract(clock_data.seconds*1.37+hash(cell+4.0));
        float wave=radius-age*0.85;
        float envelope=exp(-95.0*wave*wave)*smoothstep(0.0,0.09,age)*(1.0-age);
        tilt+=d/max(radius,0.001)*cos(wave*32.0)*envelope;
    }
    return tilt*resolved*0.04;
}

float noise2(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f*f*(3.0-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),
               mix(hash(i+vec2(0,1)),hash(i+1.0),f.x),f.y);
}

// Average sub-pixel noise towards its mean to avoid sparkling in motion.
float groundNoise(vec2 p) {
    float footprint=max(length(dFdx(p)),length(dFdy(p)));
    return mix(noise2(p),0.5,smoothstep(0.32,1.0,footprint));
}

// Convert a small surface-height field to a shading normal in world space.
vec3 detailNormal(vec3 n, float height, vec3 dx, vec3 dy) {
    vec3 tx=cross(dy,n), ty=cross(n,dx);
    float det=dot(dx,tx);
    if(abs(det)<1e-9) return n;
    return normalize(n-(dFdx(height)*tx+dFdy(height)*ty)/det);
}

float dielectricSpec(vec3 n, vec3 view, vec3 sun, float roughness) {
    vec3 halfDir=sun+view;
    float nh=clamp(dot(n,halfDir/max(length(halfDir),0.001)),0.0,1.0);
    float nv=max(dot(n,view),0.001), nl=max(dot(n,sun),0.001);
    float alpha2=pow(roughness,4.0);
    float denom=nh*nh*(alpha2-1.0)+1.0;
    float distribution=alpha2/(3.141593*denom*denom);
    float visibility=0.5/(nl*sqrt(nv*nv*(1.0-alpha2)+alpha2)
                         +nv*sqrt(nl*nl*(1.0-alpha2)+alpha2));
    float vh=clamp(dot(view,halfDir/max(length(halfDir),0.001)),0.0,1.0);
    return distribution*visibility*(0.04+0.96*pow(1.0-vh,5.0));
}
#include "materials/muelle.glsl"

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
    geometry=vec4(normalize(viewNormal),1.0/gl_FragCoord.w);
    vec3 direction = normalize(ray);
    if (surface_type == 2.0) {
        geometry=vec4(0);
        target = vec4(sky(direction),2.0);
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
        if(precipitation()>0.0) slope+=precipitation()*rainSlopes(local_xz);
        vec3 n = normalize(vec3(-slope.x,1.0,-slope.y));
        geometry.xyz=worldToView*n;
        float ndv = clamp(dot(n,-direction),0.0,1.0);
        float fresnel = 0.02 + 0.98*pow(1.0-ndv,5.0);
        vec3 reflected = reflect(direction,n);
        vec3 transmission = exp(-vec3(0.78,0.34,0.23)*depth/max(0.30,ndv));
        vec3 refracted=refract(direction,n,1.0/1.333);
        vec2 bed=local_xz+refracted.xz*min(depth,5.0)/max(0.3,-refracted.y);
        vec3 bedColor=mix(sand,texture(groundColor,bed/3.2).rgb,0.62);
        vec3 body = mix(vec3(0.018,0.124,0.106),bedColor,transmission);
        // Broaden the reflected sky lobe to soften cloud edges over unresolved ripples.
        vec3 env = mix(sky(reflected),vec3(0.44,0.59,0.67)*skyLight(),0.35);
        color = mix(body*(0.64*skyLight()+0.36*direct*keyLight()),env,fresnel);
        color += keyLight()*vec3(1.0,0.87,0.65)*direct*pow(max(dot(reflected,sun),0.0),180.0)*0.62;
        float foam = (1.0-smoothstep(0.05,0.75,depth))
                   * smoothstep(0.57,0.82,noise2(local_xz*2.0+clock_data.seconds*0.21));
        color = mix(color,vec3(0.79,0.83,0.78)*skyLight(),foam*0.77);
    } else if(surface_type==11.0) {
        color=shadePier(vec3(local_xz.x,altitude,local_xz.y),normalize(surface_normal),tint,-direction,sun,direct);
    } else if(surface_type>=8.0 && surface_type<=10.0) {
        vec3 n=normalize(surface_normal);
        vec3 geometric=n;
        bool wood=surface_type==8.0;
        vec2 metres=vec2(local_xz.x+local_xz.y*0.37,local_xz.y-local_xz.x*0.21+altitude*0.79);
        float grain=wood?groundNoise(metres*vec2(48.0,3.5)):groundNoise(metres*19.0);
        float pores=groundNoise(metres*61.0);
        float broad=groundNoise(metres*vec2(3.7,2.2));
        float height=wood?0.0022*grain+0.0006*pores:0.0025*grain+0.0011*pores;
        n=detailNormal(n,height,dFdx(ray),dFdy(ray));
        float sunDot=dot(n,sun);
        float light=surface_type==10.0?0.20+0.80*abs(sunDot):max(0.0,sunDot);
        float wet=surface_type==10.0?0.0:precipitation()*smoothstep(0.35,0.8,geometric.y);
        float cavity=mix(0.69,1.0,smoothstep(0.16,0.76,0.65*grain+0.35*pores));
        vec3 albedo=tint*(0.67+0.28*grain+0.29*broad)*mix(1.0,0.68,wet);
        vec3 ambient=mix(vec3(0.21,0.17,0.11),vec3(0.46,0.52,0.61),0.5+0.5*n.y);
        float roughness=mix((wood?0.54:0.75)+0.1*(grain-0.5),0.31,wet);
        float spec=dielectricSpec(n,-direction,sun,roughness);
        color=albedo*ambient*skyLight()*cavity
            +(albedo+vec3(spec))*light*direct*keyLight();
        if(surface_type==10.0){
            // Forward scattering through a thin leaf when looking towards the sun.
            float forwardScatter=pow(max(dot(direction,sun),0.0),4.0);
            color+=albedo*vec3(0.75,1.0,0.45)*keyLight()*direct
                   *forwardScatter*(0.08+0.20*abs(sunDot));
        }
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
            float nh=max(dot(n,halfVector),0.0);
            highlight=diffuse*(0.23*pow(nh,22.0)+0.32*pow(nh,80.0));
        } else if(surface_type==3.0) { // Fabric fibres scatter at grazing angles.
            float grazing=pow(1.0-clamp(dot(n,-direction),0.0,1.0),3.0);
            highlight=diffuse*(0.09*pow(max(dot(n,halfVector),0.0),8.0)+0.38*grazing);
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
                float footprint=clamp(fwidth(along),0.0,0.5);
                float exponent=18.0/(1.0+18.0*footprint*footprint);
                highlight=(0.58*sqrt(exponent/18.0)*pow(across,exponent)+0.16*pow(across,4.0))*strandLight;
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
            target.a=-1.0;
            return;
        }
    } else {
        vec3 n = normalize(surface_normal);
        vec3 face=cross(dFdx(ray),dFdy(ray));
        face*=sign(dot(face,n));
        if(dot(face,face)>1e-14) geometry.xyz=worldToView*normalize(face);
        mat2 rotate=mat2(0.8,-0.6,0.6,0.8);
        vec2 metres=rotate*local_xz;
        float variation=groundNoise(metres*0.48+vec2(12.1,6.7));
        float clumps=groundNoise(rotate*metres*3.2);
        float grains=groundNoise(metres*24.0);
        float soil=smoothstep(0.47,0.70,0.40*patchiness+0.38*variation+0.22*clumps);
        vec3 grass=mix(vec3(0.044,0.082,0.026),vec3(0.19,0.205,0.069),variation);
        vec3 earth=mix(vec3(0.103,0.066,0.034),vec3(0.24,0.164,0.082),clumps);
        vec3 ground=mix(grass,earth,soil)*(0.78+0.30*clumps+0.20*grains);
        float rock=smoothstep(0.09,0.55,1.0-n.y+0.12*(patchiness-0.5));
        ground=mix(ground,sand*(0.72+0.36*grains),rock);
        // Surface gradient bump mapping in metres on the geometric surface.
        float height=0.018*clumps+0.003*grains;
        vec3 dx=dFdx(ray),dy=dFdy(ray);
        vec3 tx=cross(dy,n),ty=cross(n,dx);
        float det=dot(dx,tx);
        if(abs(det)>1e-9)
            n=normalize(n-(dFdx(height)*tx+dFdy(height)*ty)/det);
        // Tiled mineral detail in world metres. Offset and rotate the second sample
        // so a single repeated feature does not dominate broad slopes.
        vec2 uv=local_xz/3.2;
        vec2 uv2=rotate*uv*0.79+vec2(0.31,0.53);
        vec3 mineral=mix(texture(groundColor,uv).rgb,texture(groundColor,uv2).rgb,variation);
        vec4 m1=texture(groundSurface,uv), m2=texture(groundSurface,uv2);
        vec2 relief=mix(m1.xy*2.0-1.0,transpose(rotate)*(m2.xy*2.0-1.0),variation);
        float exposedSoil=clamp(0.18+soil*0.78+rock*0.55,0.0,1.0);
        ground=mix(ground,mineral,exposedSoil);
        n=normalize(n+vec3(relief.x,0.0,relief.y)*exposedSoil);
        float roughness=clamp(mix(m1.a,m2.a,variation),0.5,1.0);
        float wet=precipitation()*smoothstep(0.55,0.98,n.y);
        ground*=mix(1.0,0.66,wet);
        roughness=mix(roughness,0.28,wet);
        vec3 halfDir=sun-direction;
        float ndh=max(dot(n,halfDir/max(length(halfDir),0.001)),0.0);
        float a2=pow(roughness,4.0);
        float denom=ndh*ndh*(a2-1.0)+1.0;
        float spec=a2/(3.141593*denom*denom)*0.04;
        vec3 ambient = mix(vec3(0.18,0.19,0.16),vec3(0.37,0.43,0.50),n.y*0.5+0.5);
        if (surface_type==7.0) { ambient *= tint.r; if (!hasCycle()) direct *= tint.g; }
        color = ground*(ambient*skyLight() + direct*keyLight()*vec3(0.99,0.89,0.72)*max(dot(n,sun),0.0));
        color+=direct*keyLight()*max(dot(n,sun),0.0)*spec*exposedSoil;
    }
    float haze = 1.0-exp(-length(ray)*0.00085);
    target = vec4(mix(color,vec3(0.59,0.71,0.79)*skyLight(),haze),surface_type);
}
