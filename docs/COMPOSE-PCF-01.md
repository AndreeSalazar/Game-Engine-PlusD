# COMPOSE-PCF 0.1 — omisión exacta de peso cero

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
**Decisión:** candidato optativo, NO promover. C02 local pasó; C06-U completo pendiente, piloto y perfil no confirman ganancia.

- Qué hace: en filterShadow de cascades.glsl evita comparar profundidad y acumular cuando el peso tent w==0.0. No cambia número o posición de muestras positivas, radio, nearShadowRadius, mapas, resolución ni geometría. Todos los valores de contribución válidos son no negativos; sumar cero no aporta. No se promete equivalencia de entradas no finitas.
- Qué come: posición relativa en texel, radio y pendiente del receptor. Qué entrega: misma suma ponderada de muestras positivas.
- Por qué: GPU composición domina bancos de tiempo; probar si omitir lecturas inútiles compensa el control de flujo.
- Dueños: shadow/cascades.glsl, scene/compose.frag, present.rs, passes.rs.
- PLUSD_COMPOSE_EXACT_PCF=1 activa bit6 de oldLens.y. exactSun bit5 se lee mod64, bounce mod32 intacto, legado mod8 intacto y fracción night vision preservada como codificación (precisión flotante con bit alto no evaluada con NV activo). Apagado por defecto. No combinar con otros candidatos en la medición.

## Evidencia matemática e IR
SUPER GRAFO GLSL 0.1 identifica filterShadow líneas24-44, dos loops, w consumidores lit/weights, un sitio de textura (no número de lecturas ejecutadas); Shader IR 0.3 del candidato 16 bloques alcanzables, memoria local candidatos CFG para w. No es prueba semántica completa. glslc SDK 1.4.350 Vulkan1.3 + spirv-val correctos, assembly SHA256 77d99d6ffc8855d444482551e021ed1cd915e6b5aaed71c92746cbe596a69fe5.
Oráculo f32 sintético finito, 4096 posiciones por radio: acumuladores iguales en todos, 102.400 taps por radio; peso cero 56,234375% radio1,65, 35,96484375% radio2, 0% radio2,5. No mide divergencia, muestras reales ni ciclos de GPU.

## C02 local
RTX3060, 24 frames A/B por caso, modo12, validación Vulkan/sync, S17 720p/1080p y Multimalla 1080p. S17 ambas 100% RGB exacto max0, Multimalla 99,756269% max2/255, 0 píxeles >2. Tres pares pasan C02 local; no certificación temporal ni NV activa. Sin VUID/Validation Error observados.

## Piloto C06-U y perfil separado
IMMEDIATE, 1080p, LV12, A/B/B/A, 361 frames/240 intervalos después de120, perfil de calidad idéntico por escena, sin diagnóstico durante Measure.

| Escena | A1 | B1 | B2 | A2 | Promedio A/B |
|---|---:|---:|---:|---:|---:|
| S17 FPS |106.51|110.32|110.75|113.63|110.07→110.535 (+0,42%)|
| Encuentro FPS |67.41|72.06|65.28|64.36|65.885→68.67 (+4,23%)|

S17 p95 A11,007/10,710 B10,930/11,072 ms; 0 intervalos >16,67 ambos. Encuentro p95 A16,678/16,834 B16,565/16,841; A39/B39 fuera de 60 Hz. Dispersión entre pasadas, 240 intervalos no 3600. Perfil GPU separado Encuentro, medias de 4 bloques posteriores a warmup: compose A6,5758/7,536375 ms, B7,454375/7,49655 ms. Media A7,0561 vs B7,4755 ms; las escenas también fluctúan (tiempo de escena distinto), no demuestra mejora ni permite atribuir una regresión a la divergencia. La mejora aparente de FPS no tiene corroboración de ahorro por pase; por L10 se conserva apagado. No afirmar mejora universal.

Evidencia No incluye/GI-Adaptativo-01/COMPOSE-PCF-01. Siguiente candidato independiente: para radio fijo 2 y huella interior demostrada, recorrer rectángulo 4x4 exacto en vez de rama por tap; conservar ruta clamped/variable fuera de condiciones válidas, medir antes de promover.

216 pruebas (55 backend,161 binario) aprobadas, 1 microbenchmark ignorado. Clippy backend/probe/binario sin warnings. Candidato aislado y apagado por defecto.
