#version 450
layout(location = 0) in vec3 surface_normal;
layout(location = 1) in float altitude;
layout(location=2) flat in float surface_type;
layout(location=3) in vec2 local_xz;
layout(location = 0) out vec4 target;

layout(location=4) in vec3 ray;
layout(push_constant) uniform Clock { layout(offset=64) float seconds; } clock_data;
const vec3 sunlight = vec3(-0.44, 0.29, -0.85);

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

vec3 sky(vec3 dir) {
    float elevation = max(dir.y,0.0);
    vec3 clear = mix(vec3(0.63,0.78,0.84),vec3(0.13,0.37,0.69),sqrt(elevation));
    float align = max(dot(dir,normalize(sunlight)),0.0);
    clear += vec3(0.95,0.75,0.46)*(0.28*pow(align,80.0)+smoothstep(0.99988,0.99998,align));
    vec2 p = dir.xz / max(elevation,0.08) * 1.4 + vec2(clock_data.seconds*0.009,0);
    float clouds = 0.55*noise2(p) + 0.30*noise2(p*2.07+9.2) + 0.15*noise2(p*4.13);
    float cover = smoothstep(0.46,0.72,clouds)*smoothstep(0.015,0.12,elevation);
    return mix(clear,mix(vec3(0.58,0.64,0.70),vec3(0.98,0.96,0.89),clouds),cover);
}

void main() {
    vec3 direction = normalize(ray);
    if (surface_type == 2.0) {
        target = vec4(sky(direction),1.0);
        return;
    }
    vec3 normal = normalize(surface_normal);
    vec3 sun = normalize(sunlight);
    float light = 0.35 + 0.65 * max(dot(normal, sun), 0.0);
    float rock = smoothstep(0.14, 0.65, 1.0 - normal.y + smoothstep(52.0, 90.0, altitude) * 0.28);
    vec3 albedo = mix(vec3(0.13, 0.28, 0.08), vec3(0.42, 0.35, 0.24), rock);
    if (surface_type == 1.0) {
        float t = clock_data.seconds;
        float a = dot(local_xz,vec2(0.67,0.33))+t*1.37;
        float b = dot(local_xz,vec2(-0.45,1.23))-t*1.63;
        vec2 slope = vec2(0.067,0.033)*cos(a) + vec2(-0.025,0.069)*cos(b);
        vec3 n = normalize(vec3(-slope.x,1.0,-slope.y));
        float fresnel = 0.02 + 0.98*pow(1.0-clamp(dot(n,-direction),0.0,1.0),5.0);
        vec3 reflected = reflect(direction,n);
        vec3 color = mix(vec3(0.023,0.19,0.16),sky(reflected),fresnel);
        color += vec3(1.0,0.87,0.65)*pow(max(dot(reflected,sun),0.0),220.0)*0.7;
        target = vec4(color,1.0);
        return;
    }
    target = vec4(albedo * light, 1.0);
}
