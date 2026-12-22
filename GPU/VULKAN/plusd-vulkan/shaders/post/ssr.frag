// SSR general para superficies reflectivas opacas (metal, vidrio, suelo mojado).
// Raymarcha contra el buffer de profundidad y normales de pantalla.
// Se incluye desde scene/compose.frag y se llama solo para píxeles con
// metalness alta o roughness baja.
//
// Entrada:
//   origin       - posición del píxel en espacio de cámara (vec3)
//   viewDir      - dirección hacia la cámara (vec3, ya normalizada)
//   normal       - normal de superficie en espacio de cámara (vec3)
//   roughness    - 0.0 espejo perfecto, 1.0 difuso (float)
//   metalness    - 0.0 dieléctrico, 1.0 metálico (float)
//   size         - tamaño de pantalla en píxeles (ivec2)
//   scale        - escala de proyección (float, igual que en reflectio-pantalla)
//   maxDistance  - distancia máxima de raymarch en metros (float)
//
// Salida:
//   vec3 color reflectido (negro si no hay acierto o material no reflectivo)
//
// Reglas:
//   - Solo funciona para lo visible en pantalla (no refleja lo fuera de cámara).
//   - La atenuación por roughness difunde el reflejo; metalness controla
//     cuánto del color ambiental se reemplaza por el reflejo.
//   - No requiere nuevos bindings: reusa sceneHDR (0), geometry (1) y sceneLight (8).

vec3 ssrReflect(vec3 origin, vec3 viewDir, vec3 normal, float roughness,
                float metalness, ivec2 size, float scale, float maxDistance) {
    if (metalness < 0.15 && roughness > 0.6) return vec3(0.0);

    // Dirección de reflejo especular.
    vec3 reflectDir = reflect(-viewDir, normal);
    if (dot(reflectDir, viewDir) > 0.0) return vec3(0.0); // reflejo hacia atrás

    // Fresnel simple (Schlick aproximado).
    float f0 = mix(0.04, metalness, metalness);
    float fresnel = f0 + (1.0 - f0) * pow(1.0 - max(dot(-viewDir, normal), 0.0), 5.0);

    // Longitud del rayo limitada por distancia y salida de pantalla.
    vec3 end = origin + reflectDir * maxDistance;
    vec2 center = vec2(size) * 0.5;
    vec2 startPixel = center + origin.xy * scale / origin.z;
    vec2 delta = (end.xy / end.z - origin.xy / origin.z) * scale;
    float extent = max(abs(delta.x), abs(delta.y));
    if (extent < 1.0) return vec3(0.0);

    float stride = clamp(extent / 40.0, 1.0, 4.0);
    float previousT = 0.0;
    float bestHit = 0.0;
    ivec2 bestPixel = ivec2(0);
    vec3 bestPoint = vec3(0.0);
    float bestConfidence = 0.0;

    for (int i = 1; i <= 48; ++i) {
        float t = min(float(i) * stride / extent, 1.0);
        vec2 rayPixel = startPixel + delta * t;
        if (any(lessThan(rayPixel, vec2(0))) || any(greaterThanEqual(rayPixel, vec2(size)))) break;

        ivec2 samplePixel = ivec2(rayPixel);
        vec4 surface = texelFetch(geometry, samplePixel, 0);
        if (surface.w <= 0.01) continue;

        float before = 1.0 / mix(1.0 / origin.z, 1.0 / end.z, previousT);
        float after = 1.0 / mix(1.0 / origin.z, 1.0 / end.z, t);
        float thickness = clamp(0.02 + 0.008 * surface.w, 0.03, 0.25);
        if (min(before, after) < surface.w + thickness
            && max(before, after) >= surface.w - 0.02) {

            vec3 point = vec3((vec2(samplePixel) + 0.5 - center) / scale, 1.0) * surface.w;
            vec3 fromOrigin = point - origin;
            float along = dot(fromOrigin, reflectDir);
            float miss = length(fromOrigin - reflectDir * along);
            float tolerance = max(0.045, 1.7 * stride * surface.w / scale);
            if (along > 0.09 && along <= maxDistance && miss < tolerance) {
                float facing = dot(surface.xyz, -reflectDir);
                float angleWeight = smoothstep(0.02, 0.24, abs(facing));
                float distanceWeight = 1.0 - smoothstep(18.0, maxDistance, along);
                vec2 uv = rayPixel / vec2(size);
                vec2 border = min(uv, 1.0 - uv);
                float edgeWeight = smoothstep(0.0, 0.075, min(border.x, border.y));
                float confidence = angleWeight * distanceWeight * edgeWeight
                                 * (1.0 - smoothstep(0.4, 1.0, miss / tolerance));
                if (confidence > bestConfidence) {
                    bestConfidence = confidence;
                    bestHit = t;
                    bestPixel = samplePixel;
                    bestPoint = point;
                }
            }
        }
        if (t >= 1.0) break;
        previousT = t;
    }

    if (bestConfidence <= 0.0) return vec3(0.0);

    // Muestra el color de la escena en el punto de acierto.
    vec4 sampleColor = texelFetch(sceneHDR, bestPixel, 0);
    if (sampleColor.a < 0.0) return vec3(0.0);

    // Atenuación por roughness: más roughness = reflejo más difuso y oscuro.
    float spread = 1.0 - roughness;
    vec3 reflected = sampleColor.rgb * pow(spread, 2.0) * fresnel;

    // Atenuación por distancia.
    reflected *= 1.0 - smoothstep(10.0, maxDistance, length(bestPoint - origin));

    return reflected;
}
