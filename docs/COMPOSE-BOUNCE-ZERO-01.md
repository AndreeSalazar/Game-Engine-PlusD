# COMPOSE-BOUNCE-ZERO-01 — dependencias sin aporte

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Fecha 2026-12-29. Autor del proyecto Eddi André Salazar Matos.
Laboratorio GI-Adaptativo-01. Flag PLUSD_COMPOSE_BOUNCE_ZERO=1, default off;
bit 13 solo con night_vision_amount == 0 para proteger la fracción.
Independiente de AO, PCF y ADAPTIVE_BOUNCE.

Para entradas finitas válidas, se omite el recorrido completo si todas
las componentes de reflectancia del receptor son cero, el segundo
subtrayecto si el primero tiene visibilidad cero, y emitterSun cuando
el lóbulo directo de la fuente es exactamente cero. Sin umbral.
El orden del cálculo restante y los radios permanecen.

## Resultados
C02 24 cuadros, entrada fija: S17 720p/1080p 100% exactos; Multi 1080p
99.962047%, máximo 2/255, 0 pixeles >2. Validación sin VUID observado.
C06-U piloto 1080p LV12 IMMEDIATE, warm120, sample240, A/B/B/A:
- S17 A112.83/113.07, B108.07/113.28 FPS (112.95 -> 110.675);
  tardíos 0/0, p95 A10.562/10.745 B10.563/10.640 ms.
- Encuentro A65.45/65.22, B68.54/66.12 FPS (65.335 -> 67.33),
  tardíos A80/B63, p95 A16.974/17.033 B16.868/17.070.
- Timestamps de GPU, corrida separada, últimos 4 bloques:
  S17 A4.439000/4.447000 ms, B4.439325/4.472550
  (4.443000 -> 4.455938); Encuentro A7.687275/7.706650,
  B7.702500/7.632375 (7.6969625 -> 7.6674375, menos 0.39%).
  No hay mejora de composición demostrada; FPS dispersos no corroborados.
- SPIR-V Vulkan1.3 validado, 55 backend +162 bin=217 pruebas
  aprobadas, microbenchmark previo ignorado. Clippy lib/probe y bin
  limpio; check sin preview correcto.
Evidencia privada No incluye/GI-Adaptativo-01/COMPOSE-BOUNCE-ZERO-01.
C02 local pasa, C06 global no certificado. No promover por L10.

## Próxima escala: evaluar caché de emisores, no otra rama pequeña
Análisis de rebote.glsl: la radiancia de la fuente depende de pixel/tap,
position reconstruida, profundidad, sceneHDR, sceneLight, cielo, niebla,
días, shadowCascades, material fuente y world. No depende del receptor
una vez seleccionada la fuente. Visibilidad del trayecto, facing,
reach, reflectance y elegibilidad authored sí dependen del receptor:
no guardarlas como si fueran globales.
Propuesta todavía NO implementada: prototipo aislado de preparación
de radiancia por pixel emisor en la misma frame, GPU; entrada inmutable
del grafo después del scene/shadow, barrera y consumo en composición.
Usar RGB32F (o RGBA32F si soporte/metadata lo requiere) para evitar
cuantización; RGBA32F 1080p 33,177,600 bytes (~31.64 MiB) de payload,
más tráfico y overhead real. Mapear elegibilidad y validez, fallback
original cuando no se encuentre registro. No reutilizar entre frames
sin invalidación exacta. Medir coste del nuevo pase y coste TOTAL,
comparar C02 + C06 y presupuesto VRAM; no confundir ahorro de sombra
con ahorro global. Antes de construir, medir cobertura/repetición real
de fuentes con diagnóstico acotado, ya que un pase sobre todos los
pixels puede ser peor. No se afirma ganancia antes del examen.
