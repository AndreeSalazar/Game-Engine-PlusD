// Shading for thin, two-sided surfaces. Position and relief are in metres.
vec3 shadeFoliage(vec3 point, vec3 geometricNormal, vec3 tint, vec3 view,
                  vec3 sun, float direct, out vec3 indirect) {
    vec3 n = dot(geometricNormal, view) < 0.0 ? -geometricNormal : geometricNormal;
    vec2 pattern = vec2(point.x + 0.73*point.z, point.y + 0.31*point.z);
    float fibres = groundNoise(pattern*vec2(42.0, 8.0));
    float pigment = groundNoise(pattern*3.4);
    vec3 shadingNormal = detailNormal(n, 0.0007*fibres, dFdx(point), dFdy(point));
    float ndl = dot(shadingNormal, sun);
    float rain = precipitation();

    vec3 albedo = tint * mix(0.72, 1.04, pigment) * mix(1.0, 0.80, rain);
    float front = max(ndl, 0.0);
    float back = max(-ndl, 0.0);
    float forwardScatter = pow(max(dot(-view, sun), 0.0), 3.0);
    vec3 transmission = albedo * vec3(0.82, 1.0, 0.38)
                       * back * (0.22 + 0.39*forwardScatter);
    vec3 ambient = mix(vec3(0.23, 0.21, 0.16), vec3(0.43, 0.50, 0.54), 0.5 + 0.5*n.y);

    float roughness = clamp(0.58 + 0.16*(fibres-0.5) - 0.14*rain, 0.40, 0.70);
    float sheen = min(dielectricSpec(shadingNormal, view, sun, roughness), 0.65);
    indirect=albedo*ambient*skyLight();
    return indirect
         + direct*keyLight()*(front*(albedo + vec3(0.32*sheen)) + transmission);
}
